//! SurrealDB HTTP `/sql` client.

use std::{collections::BTreeMap, fmt, time::Duration};

use reqwest::{
    Certificate, StatusCode,
    header::{HeaderMap, HeaderName, HeaderValue},
};
use serde::Deserialize;
use serde_json::Value;

use crate::sql::ident;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AuthLevel {
    #[default]
    Root,
    Namespace,
    Database,
}

impl AuthLevel {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "root" => Ok(Self::Root),
            "namespace" => Ok(Self::Namespace),
            "database" => Ok(Self::Database),
            other => Err(format!(
                "auth_level must be `root`, `namespace` or `database`, got `{other}`"
            )),
        }
    }
}

#[derive(Default, Debug)]
pub struct Config {
    pub endpoint: String,
    pub username: String,
    pub password: String,
    pub token: String,
    /// Namespace/database the credentials belong to (only used for
    /// `namespace`/`database` auth levels).
    pub namespace: String,
    pub database: String,
    pub auth_level: AuthLevel,
    pub ca_cert: String,
    pub insecure_skip_verify: bool,
    pub timeout: Duration,
    pub retries: u32,
    pub extra_headers: BTreeMap<String, String>,
}

pub struct Client {
    base: String,
    http: reqwest::Client,
    username: String,
    password: String,
    token: String,
    auth_level: AuthLevel,
    auth_ns: String,
    auth_db: String,
    retries: u32,
}

#[derive(Debug)]
pub struct Error {
    pub kind: String,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

impl Error {
    fn new(message: impl Into<String>) -> Self {
        Self {
            kind: String::new(),
            message: message.into(),
        }
    }
}

#[derive(Deserialize)]
struct Statement {
    status: String,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    result: Value,
}

impl Client {
    pub fn new(cfg: Config) -> Result<Self, Error> {
        let url = reqwest::Url::parse(&cfg.endpoint)
            .map_err(|e| Error::new(format!("invalid endpoint `{}`: {e}", cfg.endpoint)))?;
        let scheme = match url.scheme() {
            "http" | "https" => url.scheme().to_owned(),
            "ws" => "http".into(),
            "wss" => "https".into(),
            other => {
                return Err(Error::new(format!(
                    "endpoint scheme must be http, https, ws or wss, got `{other}`"
                )));
            }
        };
        let mut base = url.clone();
        base.set_scheme(&scheme)
            .map_err(|()| Error::new("cannot rewrite endpoint scheme"))?;
        let base = base.as_str().trim_end_matches('/').to_owned();

        let mut headers = HeaderMap::new();
        for (k, v) in &cfg.extra_headers {
            let name = HeaderName::from_bytes(k.as_bytes())
                .map_err(|e| Error::new(format!("invalid header name `{k}`: {e}")))?;
            let mut value = HeaderValue::from_str(v)
                .map_err(|e| Error::new(format!("invalid value for header `{k}`: {e}")))?;
            value.set_sensitive(true);
            headers.insert(name, value);
        }

        let mut b = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(cfg.timeout)
            .danger_accept_invalid_certs(cfg.insecure_skip_verify);
        if !cfg.ca_cert.is_empty() {
            let certs = Certificate::from_pem_bundle(cfg.ca_cert.as_bytes())
                .map_err(|e| Error::new(format!("ca_cert is not valid PEM: {e}")))?;
            for c in certs {
                b = b.add_root_certificate(c);
            }
        }
        let http = b
            .build()
            .map_err(|e| Error::new(format!("cannot build HTTP client: {e}")))?;

        match cfg.auth_level {
            AuthLevel::Root => {}
            AuthLevel::Namespace if cfg.namespace.is_empty() => {
                return Err(Error::new("auth_level `namespace` requires `namespace`"));
            }
            AuthLevel::Database if cfg.namespace.is_empty() || cfg.database.is_empty() => {
                return Err(Error::new(
                    "auth_level `database` requires `namespace` and `database`",
                ));
            }
            _ => {}
        }

        Ok(Self {
            base,
            http,
            username: cfg.username,
            password: cfg.password,
            token: cfg.token,
            auth_level: cfg.auth_level,
            auth_ns: cfg.namespace,
            auth_db: cfg.database,
            retries: cfg.retries,
        })
    }

    /// Runs SurrealQL under `USE NS ns DB db` and returns one result per
    /// statement of `query`. Fails on the first statement error.
    pub async fn query(
        &self,
        ns: Option<&str>,
        db: Option<&str>,
        query: &str,
    ) -> Result<Vec<Value>, Error> {
        let mut body = String::with_capacity(query.len() + 32);
        let mut skip = 0;
        match (ns, db) {
            (Some(ns), Some(db)) => {
                body.push_str(&format!("USE NS {} DB {};\n", ident(ns), ident(db)));
                skip = 1;
            }
            (Some(ns), None) => {
                body.push_str(&format!("USE NS {};\n", ident(ns)));
                skip = 1;
            }
            _ => {}
        }
        body.push_str(query);

        let mut attempt = 0u32;
        loop {
            match self.send(&body, skip).await {
                Err(Retry::Yes(_)) if attempt < self.retries => {
                    attempt += 1;
                    tokio::time::sleep(Duration::from_millis(500u64 << attempt.min(4))).await;
                }
                Err(Retry::Yes(e) | Retry::No(e)) => return Err(e),
                Ok(mut results) => {
                    results.drain(..skip.min(results.len()));
                    return Ok(results);
                }
            }
        }
    }

    /// `skip` is the number of leading `USE` statements in `body`.
    async fn send(&self, body: &str, skip: usize) -> Result<Vec<Value>, Retry> {
        let mut req = self
            .http
            .post(format!("{}/sql", self.base))
            .header("Accept", "application/json")
            .header("Content-Type", "text/plain")
            .body(body.to_owned());
        if self.auth_level != AuthLevel::Root {
            req = req.header("Surreal-NS", &self.auth_ns);
        }
        if self.auth_level == AuthLevel::Database {
            req = req.header("Surreal-DB", &self.auth_db);
        }
        if !self.token.is_empty() {
            req = req.bearer_auth(&self.token);
        } else if !self.username.is_empty() {
            req = req.basic_auth(&self.username, Some(&self.password));
        }

        let resp = req.send().await.map_err(|e| {
            // reqwest's Display stops at "error sending request"; the TLS/DNS/socket cause is in `source()`.
            let mut msg = format!("request to SurrealDB failed: {e}");
            let mut cause = std::error::Error::source(&e);
            while let Some(c) = cause {
                msg.push_str(&format!(": {c}"));
                cause = c.source();
            }
            let err = Error::new(msg);
            if e.is_connect() {
                Retry::Yes(err)
            } else {
                Retry::No(err)
            }
        })?;
        let status = resp.status();
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| Retry::No(Error::new(format!("reading SurrealDB response: {e}"))))?;

        let transient = matches!(
            status,
            StatusCode::BAD_GATEWAY | StatusCode::SERVICE_UNAVAILABLE | StatusCode::GATEWAY_TIMEOUT
        );
        let stmts: Vec<Statement> = match serde_json::from_slice(&bytes) {
            Ok(s) => s,
            Err(_) => {
                let err = Error::new(http_error(status, &bytes));
                return Err(if transient {
                    Retry::Yes(err)
                } else {
                    Retry::No(err)
                });
            }
        };
        let single_statement = stmts.len() == skip + 1;
        let mut out = Vec::with_capacity(stmts.len());
        for s in stmts {
            if s.status != "OK" {
                let message = match s.result {
                    Value::String(m) => m,
                    other => other.to_string(),
                };
                // Concurrent DEFINEs on one table can fail to commit; the server marks those as
                // retryable. Only a lone statement is re-sent, so no other statement runs twice.
                let conflict =
                    single_statement && message.contains("This transaction can be retried");
                let err = Error {
                    kind: s.kind.unwrap_or_default(),
                    message,
                };
                return Err(if conflict {
                    Retry::Yes(err)
                } else {
                    Retry::No(err)
                });
            }
            out.push(s.result);
        }
        Ok(out)
    }
}

enum Retry {
    Yes(Error),
    No(Error),
}

fn http_error(status: StatusCode, body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    if let Ok(v) = serde_json::from_str::<Value>(&text) {
        let info = v
            .get("information")
            .or_else(|| v.get("description"))
            .and_then(Value::as_str);
        if let Some(info) = info {
            return format!("SurrealDB returned HTTP {status}: {}", info.trim());
        }
    }
    let text = text.trim();
    let text: String = text.chars().take(500).collect();
    format!("SurrealDB returned HTTP {status}: {text}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcgen::{
        BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair, KeyUsagePurpose,
    };
    use std::sync::Arc;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        sync::mpsc,
    };
    use tokio_rustls::{TlsAcceptor, rustls};

    struct Pki {
        ca_pem: String,
        server: Arc<rustls::ServerConfig>,
    }

    /// reqwest built with `rustls-no-provider` panics without a process-wide provider.
    /// nextest runs each test in its own process, so every test must call this.
    #[allow(deprecated)] // the PQ-enabled provider needs aws-lc-rs
    fn crypto() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }

    fn pki() -> Pki {
        crypto();
        let ca_key = KeyPair::generate().unwrap();
        let mut ca_params = CertificateParams::new(vec![]).unwrap();
        ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        ca_params.key_usages = vec![KeyUsagePurpose::KeyCertSign];
        // Distinct subjects: with rcgen's identical default DN, Windows takes the leaf for self-signed and rejects its signature.
        ca_params
            .distinguished_name
            .push(DnType::CommonName, "test ca");
        let ca = ca_params.self_signed(&ca_key).unwrap();
        let key = KeyPair::generate().unwrap();
        let mut leaf = CertificateParams::new(vec!["localhost".into()]).unwrap();
        leaf.distinguished_name
            .push(DnType::CommonName, "localhost");
        let cert = leaf
            .signed_by(&key, &Issuer::new(ca_params, ca_key))
            .unwrap();
        let server = rustls::ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(
                vec![cert.der().clone()],
                rustls::pki_types::PrivateKeyDer::try_from(key.serialize_der()).unwrap(),
            )
            .unwrap();
        Pki {
            ca_pem: ca.pem(),
            server: Arc::new(server),
        }
    }

    /// One-shot-per-response fake SurrealDB. Replies with `statuses` in order
    /// (last one repeats) and reports each raw request head.
    async fn serve(
        tls: Option<Arc<rustls::ServerConfig>>,
        statuses: Vec<u16>,
    ) -> (String, mpsc::UnboundedReceiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let acceptor = tls.map(TlsAcceptor::from);
            for i in 0.. {
                let Ok((tcp, _)) = listener.accept().await else {
                    return;
                };
                let status = statuses[i.min(statuses.len() - 1)];
                let tx = tx.clone();
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    match acceptor {
                        Some(a) => {
                            if let Ok(s) = a.accept(tcp).await {
                                respond(s, status, tx).await;
                            }
                        }
                        None => respond(tcp, status, tx).await,
                    }
                });
            }
        });
        (format!("localhost:{port}"), rx)
    }

    async fn respond<S: AsyncReadExt + AsyncWriteExt + Unpin>(
        mut s: S,
        status: u16,
        tx: mpsc::UnboundedSender<String>,
    ) {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 1024];
        let head_end = loop {
            if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break p + 4;
            }
            match s.read(&mut chunk).await {
                Ok(n) if n > 0 => buf.extend_from_slice(&chunk[..n]),
                _ => return,
            }
        };
        let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
        let len = head
            .lines()
            .find_map(|l| {
                l.to_ascii_lowercase()
                    .strip_prefix("content-length:")
                    .map(|v| v.trim().parse::<usize>().unwrap())
            })
            .unwrap_or(0);
        while buf.len() < head_end + len {
            match s.read(&mut chunk).await {
                Ok(n) if n > 0 => buf.extend_from_slice(&chunk[..n]),
                _ => return,
            }
        }
        let _ = tx.send(head.to_ascii_lowercase());
        // 1200 / 1201: HTTP 200 whose last statement failed with a retryable conflict (one / two statements).
        let (status, body) = match status {
            200 => (200, r#"[{"status":"OK","result":1}]"#),
            1200 => (
                200,
                r#"[{"status":"ERR","kind":"Internal","result":"Failed to commit transaction due to a read or write conflict. This transaction can be retried"}]"#,
            ),
            1201 => (
                200,
                r#"[{"status":"OK","result":null},{"status":"ERR","kind":"Internal","result":"Failed to commit transaction due to a read or write conflict. This transaction can be retried"}]"#,
            ),
            other => (other, "upstream unavailable"),
        };
        let _ = s
            .write_all(
                format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            )
            .await;
        let _ = s.shutdown().await;
    }

    fn cfg(endpoint: String) -> Config {
        crypto();
        Config {
            endpoint,
            username: "root".into(),
            password: "pw".into(),
            timeout: Duration::from_secs(5),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn ca_cert_is_trusted_and_headers_are_sent() {
        let pki = pki();
        let (addr, mut rx) = serve(Some(pki.server.clone()), vec![200]).await;
        let mut c = cfg(format!("https://{addr}"));
        c.ca_cert = pki.ca_pem;
        c.extra_headers
            .insert("X-Serverless-Authorization".into(), "Bearer abc".into());
        let res = Client::new(c)
            .unwrap()
            .query(None, None, "RETURN 1;")
            .await
            .unwrap();
        assert_eq!(res, vec![Value::from(1)]);
        let head = rx.recv().await.unwrap();
        assert!(
            head.contains("x-serverless-authorization: bearer abc"),
            "{head}"
        );
        assert!(head.contains("authorization: basic "), "{head}");
    }

    #[tokio::test]
    async fn unknown_ca_is_rejected_unless_skip_verify() {
        let pki = pki();
        let (addr, _rx) = serve(Some(pki.server.clone()), vec![200]).await;
        let err = Client::new(cfg(format!("https://{addr}")))
            .unwrap()
            .query(None, None, "RETURN 1;")
            .await
            .unwrap_err();
        assert!(err.message.contains("request to SurrealDB failed"), "{err}");

        let mut c = cfg(format!("https://{addr}"));
        c.insecure_skip_verify = true;
        Client::new(c)
            .unwrap()
            .query(None, None, "RETURN 1;")
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn gateway_errors_are_retried() {
        let (addr, mut rx) = serve(None, vec![503, 502, 200]).await;
        let mut c = cfg(format!("http://{addr}"));
        c.retries = 3;
        Client::new(c)
            .unwrap()
            .query(None, None, "RETURN 1;")
            .await
            .unwrap();
        let mut seen = 0;
        while rx.try_recv().is_ok() {
            seen += 1;
        }
        assert_eq!(seen, 3);
    }

    #[tokio::test]
    async fn commit_conflicts_are_retried() {
        let (addr, mut rx) = serve(None, vec![1200, 200]).await;
        let mut c = cfg(format!("http://{addr}"));
        c.retries = 3;
        Client::new(c)
            .unwrap()
            .query(None, None, "DEFINE TABLE t;")
            .await
            .unwrap();
        let mut seen = 0;
        while rx.try_recv().is_ok() {
            seen += 1;
        }
        assert_eq!(seen, 2);
    }

    #[tokio::test]
    async fn commit_conflicts_are_not_retried_for_multi_statement_queries() {
        // Re-sending would run the first statement a second time.
        let (addr, mut rx) = serve(None, vec![1201, 200]).await;
        let mut c = cfg(format!("http://{addr}"));
        c.retries = 3;
        let err = Client::new(c)
            .unwrap()
            .query(None, None, "CREATE a; CREATE b;")
            .await
            .unwrap_err();
        assert!(err.message.contains("can be retried"), "{err}");
        let mut seen = 0;
        while rx.try_recv().is_ok() {
            seen += 1;
        }
        assert_eq!(seen, 1);
    }

    #[tokio::test]
    async fn retries_are_bounded() {
        let (addr, mut rx) = serve(None, vec![503]).await;
        let mut c = cfg(format!("http://{addr}"));
        c.retries = 1;
        let err = Client::new(c)
            .unwrap()
            .query(None, None, "RETURN 1;")
            .await
            .unwrap_err();
        assert!(err.message.contains("503"), "{err}");
        let mut seen = 0;
        while rx.try_recv().is_ok() {
            seen += 1;
        }
        assert_eq!(seen, 2);
    }
}
