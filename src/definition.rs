//! Generic resource for every `DEFINE ...` statement, parameterised by [`Kind`].
//!
//! Drift detection: the live definition (`INFO FOR ...`) is stored in the
//! computed `definition` attribute and, at apply time, in private state. If a
//! refresh finds a definition different from the one last applied, the plan
//! marks `definition` as changing, which re-applies the configuration.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use tf_provider::{
    AttributePath, Diagnostics, Resource,
    schema::Schema,
    value::{ValueAny, ValueEmpty},
};

use crate::{
    client::Client,
    kinds::{Kind, Scope, State, StateExt},
    provider::{Setting, Shared},
};

#[derive(Serialize, Deserialize, Clone)]
pub struct Private {
    /// Definition reported by the server right after the last apply.
    applied: String,
}

pub struct DefResource {
    kind: Kind,
    shared: Shared,
}

impl DefResource {
    pub fn new(kind: Kind, shared: Shared) -> Self {
        Self { kind, shared }
    }

    /// Fills `namespace` / `database` (provider defaults) or clears them when
    /// the kind's scope does not use them.
    fn fill_scope(&self, st: &mut State, config: &State) -> Result<(), (&'static str, String)> {
        let Some(scope) = self.kind.scope(st) else {
            return Ok(()); // dynamic scope not yet known
        };
        for (attr, needed, default) in [
            (
                "namespace",
                scope >= Scope::Ns,
                self.shared.default_namespace(),
            ),
            (
                "database",
                scope >= Scope::Db,
                self.shared.default_database(),
            ),
        ] {
            if !st.contains_key(attr) {
                continue;
            }
            if !needed {
                if config.is_null(attr) {
                    st.insert(attr.into(), ValueAny::Null);
                }
                continue;
            }
            if !config.is_null(attr) || st.s(attr).is_some() {
                continue; // configured, or kept from prior state
            }
            match default {
                Setting::Known(s) => st.insert(attr.into(), ValueAny::String(s)),
                Setting::Unknown => st.insert(attr.into(), ValueAny::Unknown),
                Setting::None => {
                    return Err((
                        attr,
                        format!(
                            "set `{attr}` on the resource or on the provider (SURREALDB_{})",
                            attr.to_ascii_uppercase()
                        ),
                    ));
                }
            };
        }
        Ok(())
    }

    fn session<'a>(&self, st: &'a State) -> Result<(Option<&'a str>, Option<&'a str>), String> {
        let scope = self
            .kind
            .scope(st)
            .ok_or("`level` must be `root`, `namespace` or `database`")?;
        let ns = if scope >= Scope::Ns {
            Some(st.s("namespace").ok_or("`namespace` is not known")?)
        } else {
            None
        };
        let db = if scope >= Scope::Db {
            Some(st.s("database").ok_or("`database` is not known")?)
        } else {
            None
        };
        Ok((ns, db))
    }

    /// Live definition string, or `None` when the definition does not exist.
    async fn fetch(&self, client: &Client, st: &State) -> Result<Option<String>, String> {
        let (ns, db) = self.session(st)?;
        let (info, section, key) = self.kind.lookup(st)?;
        let res = client
            .query(ns, db, &format!("{info};"))
            .await
            .map_err(|e| e.to_string())?;
        if self.kind == Kind::Record {
            // `SELECT` returns the record itself; its JSON text is the definition.
            return Ok(res.first().and_then(|v| v.get(0)).map(Json::to_string));
        }
        Ok(res
            .first()
            .and_then(|v| v.get(section))
            .and_then(|m| m.get(&key))
            .and_then(Json::as_str)
            .map(str::to_owned))
    }

    async fn apply(
        &self,
        diags: &mut Diagnostics,
        mut st: State,
        overwrite: bool,
    ) -> Option<(State, Option<Private>)> {
        let client = match self.shared.client() {
            Ok(c) => c,
            Err(e) => {
                diags.root_error("SurrealDB is not reachable", e);
                return None;
            }
        };
        let prepared = self.kind.render(&st, overwrite).and_then(|sql| {
            self.session(&st)
                .map(|(ns, db)| (sql, ns.map(str::to_owned), db.map(str::to_owned)))
        });
        let (sql, ns, db) = match prepared {
            Ok(p) => p,
            Err(e) => {
                diags.root_error("Invalid definition", e);
                return None;
            }
        };
        if let Err(e) = client.query(ns.as_deref(), db.as_deref(), &sql).await {
            let hint = if e.kind == "AlreadyExists" {
                "\n\nThe definition already exists; bring it under management with `tofu import`."
            } else {
                ""
            };
            diags.root_error(
                format!("Failed to apply {}", self.kind.type_name()),
                format!("{e}{hint}\n\nStatement: {}", redact(&sql, &st)),
            );
            return None;
        }

        // The definition now exists: from here on, always return state.
        let id = self.kind.id(&st);
        st.insert("id".into(), id.map_or(ValueAny::Null, ValueAny::String));
        match self.fetch(&client, &st).await {
            Ok(Some(def)) => {
                st.insert("definition".into(), ValueAny::String(def.clone()));
                Some((st, Some(Private { applied: def })))
            }
            Ok(None) => {
                diags.root_error(
                    format!("{} not found after DEFINE", self.kind.type_name()),
                    "SurrealDB accepted the statement but INFO does not list the definition.",
                );
                st.insert("definition".into(), ValueAny::Null);
                Some((st, None))
            }
            Err(e) => {
                diags.root_error("Failed to read back definition", e);
                st.insert("definition".into(), ValueAny::Null);
                Some((st, None))
            }
        }
    }
}

/// Removes secrets from a statement before it is shown in an error.
fn redact(sql: &str, st: &State) -> String {
    let mut out = sql.to_owned();
    for (k, v) in st {
        if let ValueAny::String(s) = v
            && matches!(k.as_str(), "password" | "passhash" | "spec")
            && !s.is_empty()
        {
            let quoted = crate::sql::lit(s);
            out = out
                .replace(&quoted, "'[REDACTED]'")
                .replace(s.as_str(), "[REDACTED]");
        }
    }
    out
}

#[async_trait]
impl Resource for DefResource {
    type State<'a> = State;
    type PrivateState<'a> = Option<Private>;
    type ProviderMetaState<'a> = ValueEmpty;

    fn schema(&self, _diags: &mut Diagnostics) -> Option<Schema> {
        Some(self.kind.schema())
    }

    async fn validate<'a>(&self, diags: &mut Diagnostics, config: Self::State<'a>) -> Option<()> {
        for (attr, msg) in self.kind.validate(&config) {
            diags.error("Invalid configuration", msg, AttributePath::new(attr));
        }
        Some(())
    }

    async fn read<'a>(
        &self,
        diags: &mut Diagnostics,
        mut state: Self::State<'a>,
        private_state: Self::PrivateState<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<(Self::State<'a>, Self::PrivateState<'a>)> {
        let client = match self.shared.client() {
            Ok(c) => c,
            Err(e) => {
                diags.root_error("Cannot refresh: SurrealDB is not reachable", e);
                return Some((state, private_state));
            }
        };
        match self.fetch(&client, &state).await {
            Ok(Some(def)) => {
                state.insert("definition".into(), ValueAny::String(def));
                Some((state, private_state))
            }
            Ok(None) => None,
            Err(e) => {
                diags.root_error(format!("Failed to read {}", self.kind.type_name()), e);
                Some((state, private_state))
            }
        }
    }

    async fn plan_create<'a>(
        &self,
        diags: &mut Diagnostics,
        proposed_state: Self::State<'a>,
        config_state: Self::State<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<(Self::State<'a>, Self::PrivateState<'a>)> {
        let mut st = proposed_state;
        if let Err((attr, msg)) = self.fill_scope(&mut st, &config_state) {
            diags.error("Missing scope", msg, AttributePath::new(attr));
            return None;
        }
        st.insert("id".into(), ValueAny::Unknown);
        st.insert("definition".into(), ValueAny::Unknown);
        Some((st, None))
    }

    async fn plan_update<'a>(
        &self,
        diags: &mut Diagnostics,
        prior_state: Self::State<'a>,
        proposed_state: Self::State<'a>,
        config_state: Self::State<'a>,
        prior_private_state: Self::PrivateState<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<(Self::State<'a>, Self::PrivateState<'a>, Vec<AttributePath>)> {
        let mut st = proposed_state;
        if let Err((attr, msg)) = self.fill_scope(&mut st, &config_state) {
            diags.error("Missing scope", msg, AttributePath::new(attr));
            return None;
        }
        let replace: Vec<AttributePath> = self
            .kind
            .force_new()
            .filter(|a| prior_state.get(*a) != st.get(*a))
            .map(AttributePath::new)
            .collect();
        let changed = self
            .kind
            .config_attrs()
            .any(|a| prior_state.get(a) != st.get(a));
        let drifted = matches!(
            (prior_state.s("definition"), &prior_private_state),
            (Some(live), Some(p)) if live != p.applied
        );
        if changed || drifted {
            st.insert("definition".into(), ValueAny::Unknown);
        }
        Some((st, prior_private_state, replace))
    }

    async fn plan_destroy<'a>(
        &self,
        _diags: &mut Diagnostics,
        _prior_state: Self::State<'a>,
        prior_private_state: Self::PrivateState<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<Self::PrivateState<'a>> {
        Some(prior_private_state)
    }

    async fn create<'a>(
        &self,
        diags: &mut Diagnostics,
        planned_state: Self::State<'a>,
        _config_state: Self::State<'a>,
        _planned_private_state: Self::PrivateState<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<(Self::State<'a>, Self::PrivateState<'a>)> {
        self.apply(diags, planned_state, false).await
    }

    async fn update<'a>(
        &self,
        diags: &mut Diagnostics,
        _prior_state: Self::State<'a>,
        planned_state: Self::State<'a>,
        _config_state: Self::State<'a>,
        _planned_private_state: Self::PrivateState<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<(Self::State<'a>, Self::PrivateState<'a>)> {
        self.apply(diags, planned_state, true).await
    }

    async fn destroy<'a>(
        &self,
        diags: &mut Diagnostics,
        prior_state: Self::State<'a>,
        _private: Self::PrivateState<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<()> {
        let client = match self.shared.client() {
            Ok(c) => c,
            Err(e) => {
                diags.root_error("SurrealDB is not reachable", e);
                return None;
            }
        };
        let run = async {
            let sql = self.kind.remove(&prior_state)?;
            let (ns, db) = self.session(&prior_state)?;
            client.query(ns, db, &sql).await.map_err(|e| e.to_string())
        };
        match run.await {
            Ok(_) => Some(()),
            Err(e) => {
                diags.root_error(format!("Failed to remove {}", self.kind.type_name()), e);
                None
            }
        }
    }

    async fn import<'a>(
        &self,
        diags: &mut Diagnostics,
        id: String,
    ) -> Option<(Self::State<'a>, Self::PrivateState<'a>)> {
        match self.kind.import_state(&id) {
            Ok(mut st) => {
                st.insert("id".into(), ValueAny::String(id));
                Some((st, None))
            }
            Err(e) => {
                diags.root_error("Invalid import id", e);
                None
            }
        }
    }
}
