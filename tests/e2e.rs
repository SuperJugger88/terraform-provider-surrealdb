//! End-to-end: applies every file in `examples/` with OpenTofu against a live SurrealDB, then checks
//! idempotency, drift repair, out-of-band deletion, import and destroy.
//!
//! A second test puts a real reverse proxy (Caddy in docker, internal CA, requires a header) in
//! front of the server and checks `ca_cert` and `extra_headers` end to end.
//!
//! Needs `tofu` on PATH and a server, so it is `#[ignore]`d: `cargo test --test e2e -- --ignored`.
//! Env: `SURREALDB_URL` (default http://localhost:8000), `SURREALDB_USERNAME` / `SURREALDB_PASSWORD` (root/root).

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

/// Examples that need a newer server than the oldest one CI tests: (file stem, minimum major version).
/// `bucket` needs 4 because on 3.x it sits behind an experimental flag.
const MIN_MAJOR: &[(&str, u32)] = &[("sequence", 3), ("api", 3), ("config", 3), ("bucket", 4)];

struct Server {
    url: String,
    user: String,
    pass: String,
    http: reqwest::Client,
}

impl Server {
    // reqwest is built with `rustls-no-provider`; same provider as src/client.rs.
    #[allow(deprecated)]
    fn from_env() -> Self {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let get = |k: &str, d: &str| env::var(k).unwrap_or_else(|_| d.into());
        Self {
            url: get("SURREALDB_URL", "http://localhost:8000"),
            user: get("SURREALDB_USERNAME", "root"),
            pass: get("SURREALDB_PASSWORD", "root"),
            http: reqwest::Client::new(),
        }
    }

    async fn wait_ready(&self) {
        for _ in 0..60 {
            if let Ok(r) = self.http.get(format!("{}/health", self.url)).send().await
                && r.status().is_success()
            {
                return;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        panic!("SurrealDB at {} did not become ready", self.url);
    }

    /// Major version from `/version`, e.g. `surrealdb-4.0.2` -> 4.
    async fn major(&self) -> u32 {
        let v = self
            .http
            .get(format!("{}/version", self.url))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        v.trim()
            .trim_start_matches("surrealdb-")
            .split('.')
            .next()
            .and_then(|m| m.parse().ok())
            .unwrap_or_else(|| panic!("unexpected /version: {v}"))
    }

    async fn sql(&self, query: &str) -> String {
        let r = self
            .http
            .post(format!("{}/sql", self.url))
            .basic_auth(&self.user, Some(&self.pass))
            .header("Accept", "application/json")
            .body(query.to_owned())
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .unwrap_or_else(|e| panic!("`{query}` failed: {e}"));
        r.text().await.unwrap()
    }
}

/// Scratch dir that is removed on drop, also when an assertion panics.
struct Work(PathBuf);

impl Work {
    fn new() -> Self {
        // Tests of one binary run in parallel threads, so the pid alone is not unique.
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = env::temp_dir().join(format!(
            "surrealdb-e2e-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// Runs `tofu <args>`; returns (exit code, stdout+stderr).
    fn tofu(&self, args: &[&str]) -> (i32, String) {
        let out = Command::new("tofu")
            .arg(format!("-chdir={}", self.0.display()))
            .args(args)
            .arg("-no-color")
            .env("TF_CLI_CONFIG_FILE", self.0.join("tofurc"))
            .env("TF_IN_AUTOMATION", "1")
            .output()
            .expect("`tofu` not found on PATH");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.code().unwrap_or(-1), text)
    }

    fn ok(&self, args: &[&str]) {
        let (rc, log) = self.tofu(args);
        assert_eq!(rc, 0, "tofu {args:?} failed:\n{log}");
    }

    /// `plan` exits 0 with no changes and 2 with pending changes.
    fn expect_plan(&self, want: i32, what: &str) {
        let (rc, log) = self.tofu(&["plan", "-detailed-exitcode"]);
        assert_eq!(rc, want, "{what} (plan exit {rc}, wanted {want}):\n{log}");
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_examples(work: &Path, major: u32) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    for (dir, prefix) in [("resources", "r"), ("data-sources", "d")] {
        for entry in fs::read_dir(root.join(dir)).unwrap() {
            let p = entry.unwrap().path();
            let stem = p.file_stem().unwrap().to_string_lossy().into_owned();
            if let Some((_, min)) = MIN_MAJOR.iter().find(|(n, min)| *n == stem && major < *min) {
                eprintln!("skip example {stem}: needs SurrealDB {min}+");
                continue;
            }
            fs::copy(&p, work.join(format!("{prefix}_{stem}.tf"))).unwrap();
        }
    }
}

#[tokio::test]
#[ignore = "needs `tofu` and a running SurrealDB (SURREALDB_URL)"]
async fn examples_apply_drift_import_destroy() {
    let db = Server::from_env();
    db.wait_ready().await;
    db.sql("REMOVE NAMESPACE IF EXISTS app;").await;

    let work = Work::new();
    let provider_dir = Path::new(env!("CARGO_BIN_EXE_terraform-provider-surrealdb"))
        .parent()
        .unwrap();
    fs::write(
        work.0.join("tofurc"),
        format!(
            "provider_installation {{\n  dev_overrides {{ \"SuperJugger88/surrealdb\" = \"{}\" }}\n  direct {{}}\n}}\n",
            provider_dir.display()
        ),
    )
    .unwrap();
    fs::write(
        work.0.join("setup.tf"),
        format!(
            r#"terraform {{
  required_providers {{
    surrealdb = {{ source = "SuperJugger88/surrealdb" }}
  }}
}}
variable "ci_password" {{ default = "pw-12345" }}
variable "jwt_key" {{ default = "0123456789abcdef0123456789abcdef" }}
provider "surrealdb" {{
  endpoint  = "{}"
  username  = "{}"
  password  = "{}"
  namespace = "app"
  database  = "main"
}}
"#,
            db.url, db.user, db.pass
        ),
    )
    .unwrap();
    copy_examples(&work.0, db.major().await);

    work.ok(&["apply", "-auto-approve"]);
    work.expect_plan(0, "second plan has no changes");

    // Same accepted values, so SurrealDB 4 lets the repair overwrite it on a table that has rows.
    db.sql("USE NS app DB main; DEFINE FIELD OVERWRITE email ON user TYPE string ASSERT string::len($value) > 3 COMMENT 'manual';")
        .await;
    work.expect_plan(2, "out-of-band field change is detected");
    work.ok(&["apply", "-auto-approve"]);
    work.expect_plan(0, "field drift is repaired");

    db.sql("USE NS app DB main; REMOVE INDEX user_email ON user;")
        .await;
    work.expect_plan(2, "out-of-band index removal is detected");
    work.ok(&["apply", "-auto-approve"]);
    work.expect_plan(0, "index is recreated");

    db.sql("USE NS app DB main; UPDATE user:admin SET email = 'other@example.com';")
        .await;
    work.expect_plan(2, "out-of-band record change is detected");
    work.ok(&["apply", "-auto-approve"]);
    work.expect_plan(0, "record drift is repaired");

    work.ok(&["state", "rm", "surrealdb_index.email"]);
    work.ok(&[
        "import",
        "surrealdb_index.email",
        "app/main/user/user_email",
    ]);
    work.ok(&["apply", "-auto-approve"]);
    work.expect_plan(0, "import then apply converges");

    work.ok(&["destroy", "-auto-approve"]);
    assert!(
        !db.sql("INFO FOR ROOT;")
            .await
            .contains("DEFINE NAMESPACE app"),
        "namespace `app` still exists after destroy"
    );
}

/// Caddy with its internal CA in front of SurrealDB; refuses requests without `X-Api-Key: s3cret`.
struct Proxy(String);

impl Proxy {
    fn start(upstream_port: &str, port: u16) -> (Self, String) {
        let name = format!("surrealdb-e2e-proxy-{}", std::process::id());
        let docker = |args: &[&str]| {
            Command::new("docker")
                .args(args)
                .output()
                .expect("`docker` not found on PATH")
        };
        let caddyfile = format!(
            "{{\n  auto_https disable_redirects\n}}\nhttps://localhost:{port} {{\n  tls internal\n  @anon not header X-Api-Key s3cret\n  respond @anon 401\n  reverse_proxy host.docker.internal:{upstream_port}\n}}\n"
        );
        let out = docker(&[
            "run",
            "-d",
            "--name",
            &name,
            "--add-host=host.docker.internal:host-gateway",
            "-p",
            &format!("{port}:{port}"),
            "-e",
            &format!("CADDYFILE={caddyfile}"),
            "caddy:2",
            "sh",
            "-c",
            "printf '%b' \"$CADDYFILE\" > /tmp/Caddyfile && caddy run --config /tmp/Caddyfile --adapter caddyfile",
        ]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let proxy = Self(name.clone());
        // Caddy writes its root CA on first start.
        for _ in 0..30 {
            let ca = docker(&[
                "exec",
                &name,
                "cat",
                "/data/caddy/pki/authorities/local/root.crt",
            ]);
            if ca.status.success() {
                return (proxy, String::from_utf8(ca.stdout).unwrap());
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        panic!("Caddy did not produce a root CA");
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        let _ = Command::new("docker").args(["rm", "-f", &self.0]).output();
    }
}

#[tokio::test]
#[ignore = "needs `tofu`, docker and a running SurrealDB (SURREALDB_URL)"]
async fn tls_proxy_needs_ca_cert_and_extra_headers() {
    let db = Server::from_env();
    db.wait_ready().await;
    let upstream_port = db
        .url
        .rsplit(':')
        .next()
        .unwrap()
        .trim_end_matches('/')
        .to_owned();
    let (_proxy, ca) = Proxy::start(&upstream_port, 18443);

    let work = Work::new();
    let provider_dir = Path::new(env!("CARGO_BIN_EXE_terraform-provider-surrealdb"))
        .parent()
        .unwrap();
    fs::write(
        work.0.join("tofurc"),
        format!(
            "provider_installation {{\n  dev_overrides {{ \"SuperJugger88/surrealdb\" = \"{}\" }}\n  direct {{}}\n}}\n",
            provider_dir.display()
        ),
    )
    .unwrap();
    fs::write(work.0.join("ca.pem"), ca).unwrap();
    let config = |extra: &str| {
        format!(
            r#"terraform {{
  required_providers {{
    surrealdb = {{ source = "SuperJugger88/surrealdb" }}
  }}
}}
provider "surrealdb" {{
  endpoint = "https://localhost:18443"
  username = "{}"
  password = "{}"
  retries  = 0
{extra}
}}
resource "surrealdb_namespace" "proxied" {{
  name = "proxied"
}}
"#,
            db.user, db.pass
        )
    };
    let with_header = r#"  ca_cert  = file("ca.pem")
  extra_headers = { "X-Api-Key" = "s3cret" }"#;
    let tf = work.0.join("main.tf");

    // Trusted CA but no header: the proxy answers 401.
    fs::write(&tf, config("  ca_cert = file(\"ca.pem\")")).unwrap();
    let (rc, log) = work.tofu(&["apply", "-auto-approve"]);
    assert_ne!(rc, 0, "apply without the header must fail:\n{log}");
    assert!(log.contains("401"), "expected the proxy's 401:\n{log}");

    // Header but the proxy's CA is unknown: TLS verification fails.
    fs::write(
        &tf,
        config("  extra_headers = { \"X-Api-Key\" = \"s3cret\" }"),
    )
    .unwrap();
    let (rc, log) = work.tofu(&["apply", "-auto-approve"]);
    assert_ne!(rc, 0, "apply without ca_cert must fail:\n{log}");

    fs::write(&tf, config(with_header)).unwrap();
    work.ok(&["apply", "-auto-approve"]);
    assert!(
        db.sql("INFO FOR ROOT;")
            .await
            .contains("DEFINE NAMESPACE proxied")
    );
    work.ok(&["destroy", "-auto-approve"]);
}
