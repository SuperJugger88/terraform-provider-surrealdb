use std::{
    collections::{BTreeMap, HashMap},
    env,
    sync::{Arc, RwLock},
    time::Duration,
};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tf_provider::{
    AttributePath, Diagnostics, DynamicDataSource, DynamicResource, Provider, map,
    schema::{Attribute, AttributeConstraint, AttributeType, Block, Description, Schema},
    value::{Value, ValueEmpty},
};

use crate::{
    client::{AuthLevel, Client, Config as ClientConfig},
    definition::DefResource,
    kinds,
    query::{InfoDataSource, QueryDataSource, QueryResource},
};

/// A provider-level default that may not be known yet at plan time.
#[derive(Clone, Debug, Default)]
pub enum Setting {
    #[default]
    None,
    Known(String),
    Unknown,
}

struct Inner {
    namespace: Setting,
    database: Setting,
    client: Result<Arc<Client>, String>,
}

/// State shared between the provider and every resource / data source.
#[derive(Clone)]
pub struct Shared(Arc<RwLock<Inner>>);

impl Shared {
    fn new() -> Self {
        Self(Arc::new(RwLock::new(Inner {
            namespace: Setting::None,
            database: Setting::None,
            client: Err("the provider has not been configured".into()),
        })))
    }

    pub fn client(&self) -> Result<Arc<Client>, String> {
        self.0
            .read()
            .expect("provider state poisoned")
            .client
            .clone()
    }

    pub fn default_namespace(&self) -> Setting {
        self.0
            .read()
            .expect("provider state poisoned")
            .namespace
            .clone()
    }

    pub fn default_database(&self) -> Setting {
        self.0
            .read()
            .expect("provider state poisoned")
            .database
            .clone()
    }

    /// Explicit values win; otherwise known provider defaults apply.
    pub fn session(&self, ns: Option<&str>, db: Option<&str>) -> (Option<String>, Option<String>) {
        let inner = self.0.read().expect("provider state poisoned");
        let pick = |v: Option<&str>, d: &Setting| match (v, d) {
            (Some(v), _) => Some(v.to_owned()),
            (None, Setting::Known(d)) => Some(d.clone()),
            _ => None,
        };
        (pick(ns, &inner.namespace), pick(db, &inner.database))
    }
}

pub struct SurrealProvider {
    shared: Shared,
}

impl Default for SurrealProvider {
    fn default() -> Self {
        Self {
            shared: Shared::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    endpoint: Value<String>,
    username: Value<String>,
    password: Value<String>,
    token: Value<String>,
    namespace: Value<String>,
    database: Value<String>,
    auth_level: Value<String>,
    ca_cert: Value<String>,
    insecure_skip_verify: Value<bool>,
    timeout_seconds: Value<i64>,
    retries: Value<i64>,
    extra_headers: Value<BTreeMap<String, String>>,
}

fn str_attr(doc: &str, sensitive: bool) -> Attribute {
    Attribute {
        attr_type: AttributeType::String,
        description: Description::plain(doc),
        constraint: AttributeConstraint::Optional,
        sensitive,
        ..Default::default()
    }
}

/// Attribute value, falling back to an environment variable.
fn pick(v: &Value<String>, env_var: &str) -> Setting {
    match v {
        Value::Value(s) => Setting::Known(s.clone()),
        Value::Unknown => Setting::Unknown,
        Value::Null => match env::var(env_var) {
            Ok(s) if !s.is_empty() => Setting::Known(s),
            _ => Setting::None,
        },
    }
}

#[async_trait]
impl Provider for SurrealProvider {
    type Config<'a> = Config;
    type MetaState<'a> = ValueEmpty;

    fn schema(&self, _diags: &mut Diagnostics) -> Option<Schema> {
        Some(Schema {
            version: 1,
            block: Block {
                version: 1,
                description: Description::plain(
                    "Manage SurrealDB (v2+) namespaces, databases, schema, users and access methods over the HTTP API. \
                     Every connection setting can also come from a SURREALDB_* environment variable.",
                ),
                attributes: map! {
                    "endpoint" => str_attr("Server URL (http, https, ws or wss). Env: SURREALDB_URL.", false),
                    "username" => str_attr("Env: SURREALDB_USERNAME.", false),
                    "password" => str_attr("Env: SURREALDB_PASSWORD.", true),
                    "token" => str_attr("Bearer token; takes precedence over username/password. Env: SURREALDB_TOKEN.", true),
                    "namespace" => str_attr(
                        "Default namespace for namespace/database scoped resources. With `auth_level` other than `root` it is also the namespace the credentials belong to. Env: SURREALDB_NAMESPACE.",
                        false,
                    ),
                    "database" => str_attr(
                        "Default database for database scoped resources. With `auth_level = \"database\"` it is also the database the credentials belong to. Env: SURREALDB_DATABASE.",
                        false,
                    ),
                    "auth_level" => str_attr(
                        "Level of the credentials: `root` (default), `namespace` or `database`. Env: SURREALDB_AUTH_LEVEL.",
                        false,
                    ),
                    "ca_cert" => str_attr(
                        "PEM CA bundle to trust in addition to the system roots (private CA, AWS Private CA, internal GCP CA). Env: SURREALDB_CA_CERT.",
                        false,
                    ),
                    "insecure_skip_verify" => Attribute {
                        attr_type: AttributeType::Bool,
                        description: Description::plain("Skip TLS certificate verification. Env: SURREALDB_INSECURE_SKIP_VERIFY."),
                        constraint: AttributeConstraint::Optional,
                        ..Default::default()
                    },
                    "timeout_seconds" => Attribute {
                        attr_type: AttributeType::Number,
                        description: Description::plain("Per-request timeout. Default 120."),
                        constraint: AttributeConstraint::Optional,
                        ..Default::default()
                    },
                    "retries" => Attribute {
                        attr_type: AttributeType::Number,
                        description: Description::plain(
                            "Retries with exponential backoff on connection errors and HTTP 502/503/504 \
                             (load balancers and ingresses warming up). Default 3.",
                        ),
                        constraint: AttributeConstraint::Optional,
                        ..Default::default()
                    },
                    "extra_headers" => Attribute {
                        attr_type: AttributeType::Map(Box::new(AttributeType::String)),
                        description: Description::plain(
                            "Additional HTTP headers sent with every request, e.g. `Proxy-Authorization` for GCP IAP, \
                             or `X-Api-Key` for an API gateway in front of SurrealDB. Values are treated as sensitive on the wire.",
                        ),
                        constraint: AttributeConstraint::Optional,
                        sensitive: true,
                        ..Default::default()
                    },
                },
                ..Default::default()
            },
        })
    }

    async fn configure<'a>(
        &self,
        diags: &mut Diagnostics,
        _terraform_version: String,
        config: Self::Config<'a>,
    ) -> Option<()> {
        let endpoint = pick(&config.endpoint, "SURREALDB_URL");
        let username = pick(&config.username, "SURREALDB_USERNAME");
        let password = pick(&config.password, "SURREALDB_PASSWORD");
        let token = pick(&config.token, "SURREALDB_TOKEN");
        let namespace = pick(&config.namespace, "SURREALDB_NAMESPACE");
        let database = pick(&config.database, "SURREALDB_DATABASE");
        let auth_level = pick(&config.auth_level, "SURREALDB_AUTH_LEVEL");
        let ca_cert = pick(&config.ca_cert, "SURREALDB_CA_CERT");

        let mut unknown: Vec<&str> = [
            ("endpoint", &endpoint),
            ("username", &username),
            ("password", &password),
            ("token", &token),
            ("auth_level", &auth_level),
            ("ca_cert", &ca_cert),
        ]
        .into_iter()
        .filter(|(_, v)| matches!(v, Setting::Unknown))
        .map(|(k, _)| k)
        .collect();
        if matches!(config.insecure_skip_verify, Value::Unknown) {
            unknown.push("insecure_skip_verify");
        }
        if matches!(config.extra_headers, Value::Unknown) {
            unknown.push("extra_headers");
        }
        if matches!(config.timeout_seconds, Value::Unknown) {
            unknown.push("timeout_seconds");
        }
        if matches!(config.retries, Value::Unknown) {
            unknown.push("retries");
        }
        if (matches!(namespace, Setting::Unknown) || matches!(database, Setting::Unknown))
            && !matches!(auth_level, Setting::None)
        {
            unknown.push("namespace/database");
        }

        // Unknown connection settings (e.g. an endpoint created in the same
        // run) defer all remote calls to apply time; creating resources can
        // still be planned.
        if !unknown.is_empty() {
            let mut inner = self.shared.0.write().expect("provider state poisoned");
            inner.namespace = namespace;
            inner.database = database;
            inner.client = Err(format!(
                "provider settings are not known until apply: {}",
                unknown.join(", ")
            ));
            return Some(());
        }

        let text = |d: &Setting| match d {
            Setting::Known(s) => s.clone(),
            _ => String::new(),
        };
        let attr_err = |diags: &mut Diagnostics, attr: &'static str, msg: String| {
            diags.error(
                "Invalid provider configuration",
                msg,
                AttributePath::new(attr),
            );
        };

        let endpoint = text(&endpoint);
        if endpoint.is_empty() {
            attr_err(diags, "endpoint", "set `endpoint` or SURREALDB_URL".into());
            return None;
        }
        let auth_level = match auth_level {
            Setting::Known(s) => match AuthLevel::parse(&s) {
                Ok(l) => l,
                Err(e) => {
                    attr_err(diags, "auth_level", e);
                    return None;
                }
            },
            _ => AuthLevel::Root,
        };
        let insecure = match &config.insecure_skip_verify {
            Value::Value(b) => *b,
            _ => matches!(
                env::var("SURREALDB_INSECURE_SKIP_VERIFY").as_deref(),
                Ok("1" | "true" | "TRUE" | "True")
            ),
        };
        let int =
            |v: &Value<i64>, default: u64, attr: &'static str, diags: &mut Diagnostics| match v {
                Value::Value(n) if *n >= 0 => Some(*n as u64),
                Value::Value(n) => {
                    attr_err(diags, attr, format!("must not be negative, got {n}"));
                    None
                }
                _ => Some(default),
            };
        let timeout = int(&config.timeout_seconds, 120, "timeout_seconds", diags)?;
        let retries = int(&config.retries, 3, "retries", diags)?;

        let cfg = ClientConfig {
            endpoint,
            username: text(&username),
            password: text(&password),
            token: text(&token),
            namespace: text(&namespace),
            database: text(&database),
            auth_level,
            ca_cert: text(&ca_cert),
            insecure_skip_verify: insecure,
            timeout: Duration::from_secs(timeout),
            retries: retries.min(10) as u32,
            extra_headers: config.extra_headers.as_option().unwrap_or_default(),
        };
        match Client::new(cfg) {
            Ok(c) => {
                let mut inner = self.shared.0.write().expect("provider state poisoned");
                inner.namespace = namespace;
                inner.database = database;
                inner.client = Ok(Arc::new(c));
                Some(())
            }
            Err(e) => {
                diags.root_error("Invalid provider configuration", e.to_string());
                None
            }
        }
    }

    fn get_resources(
        &self,
        _diags: &mut Diagnostics,
    ) -> Option<HashMap<String, Box<dyn DynamicResource>>> {
        let mut m: HashMap<String, Box<dyn DynamicResource>> = HashMap::new();
        for kind in kinds::ALL {
            m.insert(
                kind.type_name().into(),
                Box::new(DefResource::new(kind, self.shared.clone())),
            );
        }
        m.insert(
            "query".into(),
            Box::new(QueryResource::new(self.shared.clone())),
        );
        Some(m)
    }

    fn get_data_sources(
        &self,
        _diags: &mut Diagnostics,
    ) -> Option<HashMap<String, Box<dyn DynamicDataSource>>> {
        let mut m: HashMap<String, Box<dyn DynamicDataSource>> = HashMap::new();
        m.insert(
            "query".into(),
            Box::new(QueryDataSource::new(self.shared.clone())),
        );
        m.insert(
            "info".into(),
            Box::new(InfoDataSource::new(self.shared.clone())),
        );
        Some(m)
    }
}
