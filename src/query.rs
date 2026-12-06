//! Escape hatch: arbitrary SurrealQL as a resource (`up` / `down`) and as a
//! data source.

use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tf_provider::{
    AttributePath, DataSource, Diagnostics, Resource, map,
    schema::{Attribute, AttributeConstraint, AttributeType, Block, Description, Schema},
    value::{Value, ValueEmpty},
};

use crate::provider::Shared;

fn attr(ty: AttributeType, c: AttributeConstraint, doc: &str) -> Attribute {
    Attribute {
        attr_type: ty,
        description: Description::plain(doc),
        constraint: c,
        ..Default::default()
    }
}

const NS_DOC: &str = "Namespace to run in. Defaults to the provider `namespace`; unset and no default means no `USE`.";
const DB_DOC: &str = "Database to run in. Defaults to the provider `database`.";

async fn run(
    shared: &Shared,
    ns: Option<&str>,
    db: Option<&str>,
    sql: &str,
    diags: &mut Diagnostics,
) -> Option<String> {
    let client = match shared.client() {
        Ok(c) => c,
        Err(e) => {
            diags.root_error("SurrealDB is not reachable", e);
            return None;
        }
    };
    let (ns, db) = shared.session(ns, db);
    // `USE DB` without a namespace is invalid; drop a lone database.
    let db = if ns.is_some() { db } else { None };
    match client.query(ns.as_deref(), db.as_deref(), sql).await {
        Ok(results) => match serde_json::to_string(&results) {
            Ok(s) => Some(s),
            Err(e) => {
                diags.root_error("Cannot encode query result", e.to_string());
                None
            }
        },
        Err(e) => {
            diags.root_error("Query failed", e.to_string());
            None
        }
    }
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct QueryState {
    id: Value<String>,
    namespace: Value<String>,
    database: Value<String>,
    up: Value<String>,
    down: Value<String>,
    triggers: Value<BTreeMap<String, String>>,
    result: Value<String>,
}

pub struct QueryResource {
    shared: Shared,
}

impl QueryResource {
    pub fn new(shared: Shared) -> Self {
        Self { shared }
    }
}

#[async_trait]
impl Resource for QueryResource {
    type State<'a> = QueryState;
    type PrivateState<'a> = ValueEmpty;
    type ProviderMetaState<'a> = ValueEmpty;

    fn schema(&self, _diags: &mut Diagnostics) -> Option<Schema> {
        use AttributeConstraint::*;
        use AttributeType::*;
        Some(Schema {
            version: 1,
            block: Block {
                version: 1,
                description: Description::plain(
                    "Runs arbitrary SurrealQL. `up` runs on create, `down` (optional) on destroy. \
                     Any change to `up`, `namespace`, `database` or `triggers` re-runs it by recreating the resource. \
                     Statements should be idempotent (`... IF NOT EXISTS`, `UPSERT`) or `down` must undo them.",
                ),
                attributes: map! {
                    "id" => attr(String, Computed, "Unique id of this execution."),
                    "namespace" => attr(String, Optional, NS_DOC),
                    "database" => attr(String, Optional, DB_DOC),
                    "up" => attr(String, Required, "SurrealQL run on create."),
                    "down" => attr(String, Optional, "SurrealQL run on destroy."),
                    "triggers" => attr(Map(Box::new(String)), Optional, "Arbitrary values; changing any of them re-runs `up`."),
                    "result" => attr(String, Computed, "JSON array with one result per statement of `up`; use `jsondecode`."),
                },
                ..Default::default()
            },
        })
    }

    async fn read<'a>(
        &self,
        _diags: &mut Diagnostics,
        state: Self::State<'a>,
        private_state: Self::PrivateState<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<(Self::State<'a>, Self::PrivateState<'a>)> {
        Some((state, private_state))
    }

    async fn plan_create<'a>(
        &self,
        _diags: &mut Diagnostics,
        proposed_state: Self::State<'a>,
        _config_state: Self::State<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<(Self::State<'a>, Self::PrivateState<'a>)> {
        let mut st = proposed_state;
        st.id = Value::Unknown;
        st.result = Value::Unknown;
        Some((st, Default::default()))
    }

    async fn plan_update<'a>(
        &self,
        _diags: &mut Diagnostics,
        prior_state: Self::State<'a>,
        proposed_state: Self::State<'a>,
        _config_state: Self::State<'a>,
        prior_private_state: Self::PrivateState<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<(Self::State<'a>, Self::PrivateState<'a>, Vec<AttributePath>)> {
        let mut replace = Vec::new();
        if prior_state.up != proposed_state.up {
            replace.push(AttributePath::new("up"));
        }
        if prior_state.namespace != proposed_state.namespace {
            replace.push(AttributePath::new("namespace"));
        }
        if prior_state.database != proposed_state.database {
            replace.push(AttributePath::new("database"));
        }
        if prior_state.triggers != proposed_state.triggers {
            replace.push(AttributePath::new("triggers"));
        }
        Some((proposed_state, prior_private_state, replace))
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
        private_state: Self::PrivateState<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<(Self::State<'a>, Self::PrivateState<'a>)> {
        let mut st = planned_state;
        let result = run(
            &self.shared,
            st.namespace.as_ref_option().map(String::as_str),
            st.database.as_ref_option().map(String::as_str),
            st.up
                .as_ref_option()
                .map(String::as_str)
                .unwrap_or_default(),
            diags,
        )
        .await?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        st.id = Value::Value(format!("{nanos:x}"));
        st.result = Value::Value(result);
        Some((st, private_state))
    }

    async fn update<'a>(
        &self,
        _diags: &mut Diagnostics,
        _prior_state: Self::State<'a>,
        planned_state: Self::State<'a>,
        _config_state: Self::State<'a>,
        private_state: Self::PrivateState<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<(Self::State<'a>, Self::PrivateState<'a>)> {
        // Only `down` can change in place.
        Some((planned_state, private_state))
    }

    async fn destroy<'a>(
        &self,
        diags: &mut Diagnostics,
        prior_state: Self::State<'a>,
        _private_state: Self::PrivateState<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<()> {
        let Some(down) = prior_state.down.as_ref_option() else {
            return Some(());
        };
        run(
            &self.shared,
            prior_state.namespace.as_ref_option().map(String::as_str),
            prior_state.database.as_ref_option().map(String::as_str),
            down,
            diags,
        )
        .await
        .map(|_| ())
    }
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct QueryDataState {
    id: Value<String>,
    namespace: Value<String>,
    database: Value<String>,
    query: Value<String>,
    result: Value<String>,
}

pub struct QueryDataSource {
    shared: Shared,
}

impl QueryDataSource {
    pub fn new(shared: Shared) -> Self {
        Self { shared }
    }
}

#[async_trait]
impl DataSource for QueryDataSource {
    type State<'a> = QueryDataState;
    type ProviderMetaState<'a> = ValueEmpty;

    fn schema(&self, _diags: &mut Diagnostics) -> Option<Schema> {
        use AttributeConstraint::*;
        use AttributeType::*;
        Some(Schema {
            version: 1,
            block: Block {
                version: 1,
                description: Description::plain(
                    "Runs a SurrealQL query on every read and exposes the results.",
                ),
                attributes: map! {
                    "id" => attr(String, Computed, "Identifier of this read."),
                    "namespace" => attr(String, Optional, NS_DOC),
                    "database" => attr(String, Optional, DB_DOC),
                    "query" => attr(String, Required, "SurrealQL to run; should be read-only."),
                    "result" => attr(String, Computed, "JSON array with one result per statement; use `jsondecode`."),
                },
                ..Default::default()
            },
        })
    }

    async fn read<'a>(
        &self,
        diags: &mut Diagnostics,
        config: Self::State<'a>,
        _meta: Self::ProviderMetaState<'a>,
    ) -> Option<Self::State<'a>> {
        let mut st = config;
        let result = run(
            &self.shared,
            st.namespace.as_ref_option().map(String::as_str),
            st.database.as_ref_option().map(String::as_str),
            st.query
                .as_ref_option()
                .map(String::as_str)
                .unwrap_or_default(),
            diags,
        )
        .await?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        st.id = Value::Value(format!("{nanos:x}"));
        st.result = Value::Value(result);
        Some(st)
    }
}
