//! Declarative description of every `DEFINE ...` statement the provider
//! manages: attributes, SurrealQL rendering, removal and read-back lookup.
//!
//! One generic resource ([`crate::definition::DefResource`]) is instantiated per
//! [`Kind`], so adding a new `DEFINE` statement is a table entry plus a
//! `render` arm.

use std::collections::{BTreeMap, HashMap};

use tf_provider::{
    schema::{Attribute, AttributeConstraint, AttributeType, Block, Description, Schema},
    value::ValueAny,
};

use crate::sql::{ident, is_path_name, lit};

pub type State = BTreeMap<String, ValueAny>;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Scope {
    Root,
    Ns,
    Db,
}

impl Scope {
    fn keyword(self) -> &'static str {
        match self {
            Scope::Root => "ROOT",
            Scope::Ns => "NAMESPACE",
            Scope::Db => "DATABASE",
        }
    }

    pub fn from_level(s: &str) -> Option<Self> {
        match s {
            "root" => Some(Scope::Root),
            "namespace" => Some(Scope::Ns),
            "database" => Some(Scope::Db),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Ty {
    Str,
    Bool,
    List,
}

#[derive(Clone, Copy)]
pub struct A {
    pub name: &'static str,
    pub ty: Ty,
    pub required: bool,
    pub sensitive: bool,
    /// Changing the value destroys and recreates the resource.
    pub force_new: bool,
    pub doc: &'static str,
}

const fn a(name: &'static str, ty: Ty, required: bool, doc: &'static str) -> A {
    A {
        name,
        ty,
        required,
        sensitive: false,
        force_new: false,
        doc,
    }
}

impl A {
    const fn sens(mut self) -> Self {
        self.sensitive = true;
        self
    }
    const fn replaces(mut self) -> Self {
        self.force_new = true;
        self
    }
}

const NAME: A = a(
    "name",
    Ty::Str,
    true,
    "Name of the definition. Changing it recreates the resource.",
)
.replaces();
const COMMENT: A = a(
    "comment",
    Ty::Str,
    false,
    "Comment stored with the definition.",
);
const PERMISSIONS: A = a(
    "permissions",
    Ty::Str,
    false,
    "SurrealQL following `PERMISSIONS`: `NONE`, `FULL` or e.g. `FOR select WHERE published = true, FOR create, update, delete NONE`.",
);
const CHANGEFEED: A = a(
    "changefeed",
    Ty::Str,
    false,
    "Change feed retention duration, e.g. `1h`.",
);
const CHANGEFEED_ORIGINAL: A = a(
    "changefeed_include_original",
    Ty::Bool,
    false,
    "Add `INCLUDE ORIGINAL` to the change feed. Requires `changefeed`.",
);
const TABLE: A = a(
    "table",
    Ty::Str,
    true,
    "Table the definition belongs to. Changing it recreates the resource.",
)
.replaces();
const LEVEL: A = a(
    "level",
    Ty::Str,
    true,
    "`root`, `namespace` or `database`. Changing it recreates the resource.",
)
.replaces();
const SESSION_DURATION: A = a(
    "session_duration",
    Ty::Str,
    false,
    "Session duration, e.g. `6h`.",
);
const TOKEN_DURATION: A = a(
    "token_duration",
    Ty::Str,
    false,
    "Token duration, e.g. `1h`.",
);

const NAMESPACE_ATTRS: &[A] = &[NAME, COMMENT];
const DATABASE_ATTRS: &[A] = &[NAME, COMMENT, CHANGEFEED, CHANGEFEED_ORIGINAL];
const TABLE_ATTRS: &[A] = &[
    NAME,
    a("type", Ty::Str, false, "`normal`, `any` or `relation`."),
    a(
        "schemafull",
        Ty::Bool,
        false,
        "`true` renders SCHEMAFULL, `false` SCHEMALESS; unset leaves the server default.",
    ),
    a(
        "drop",
        Ty::Bool,
        false,
        "Render `DROP` (table only receives change feed data).",
    ),
    a(
        "relation_from",
        Ty::List,
        false,
        "Tables allowed on the `IN` side. Requires `type = \"relation\"`.",
    ),
    a(
        "relation_to",
        Ty::List,
        false,
        "Tables allowed on the `OUT` side. Requires `type = \"relation\"`.",
    ),
    a(
        "enforced",
        Ty::Bool,
        false,
        "Render `ENFORCED` (relation endpoints must exist). Requires `type = \"relation\"`.",
    ),
    a(
        "view",
        Ty::Str,
        false,
        "SurrealQL `SELECT ...` that defines a view table (rendered after `AS`).",
    ),
    CHANGEFEED,
    CHANGEFEED_ORIGINAL,
    PERMISSIONS,
    COMMENT,
];
const FIELD_ATTRS: &[A] = &[
    TABLE,
    a(
        "name",
        Ty::Str,
        true,
        "Field name or idiom, e.g. `email` or `address.city`. Changing it recreates the resource.",
    )
    .replaces(),
    a(
        "type",
        Ty::Str,
        false,
        "SurrealQL type, e.g. `string`, `option<int>`, `record<user>`.",
    ),
    a(
        "flexible",
        Ty::Bool,
        false,
        "Render `FLEXIBLE` (object fields may hold undeclared keys). Requires `type`.",
    ),
    a(
        "default",
        Ty::Str,
        false,
        "SurrealQL expression for `DEFAULT`.",
    ),
    a(
        "default_always",
        Ty::Bool,
        false,
        "Render `DEFAULT ALWAYS`. Requires `default`.",
    ),
    a("readonly", Ty::Bool, false, "Render `READONLY`."),
    a("value", Ty::Str, false, "SurrealQL expression for `VALUE`."),
    a(
        "assert",
        Ty::Str,
        false,
        "SurrealQL expression for `ASSERT`.",
    ),
    PERMISSIONS,
    COMMENT,
];
const INDEX_ATTRS: &[A] = &[
    TABLE,
    NAME,
    a(
        "fields",
        Ty::List,
        true,
        "Indexed fields (SurrealQL idioms).",
    ),
    a(
        "unique",
        Ty::Bool,
        false,
        "Render `UNIQUE`. Mutually exclusive with `options`.",
    ),
    a(
        "options",
        Ty::Str,
        false,
        "Raw index type clause, e.g. `SEARCH ANALYZER ascii BM25 HIGHLIGHTS`, `HNSW DIMENSION 4 DIST COSINE`. Mutually exclusive with `unique`.",
    ),
    COMMENT,
];
const EVENT_ATTRS: &[A] = &[
    TABLE,
    NAME,
    a(
        "when",
        Ty::Str,
        true,
        "SurrealQL condition (rendered after `WHEN`).",
    ),
    a(
        "then",
        Ty::Str,
        true,
        "SurrealQL action (rendered after `THEN`), e.g. `{ CREATE log SET ... }`.",
    ),
    COMMENT,
];
const ANALYZER_ATTRS: &[A] = &[
    NAME,
    a(
        "tokenizers",
        Ty::List,
        false,
        "Tokenizers, e.g. `blank`, `class`, `camel`, `punct`.",
    ),
    a(
        "filters",
        Ty::List,
        false,
        "Filters, e.g. `lowercase`, `ascii`, `snowball(english)`, `ngram(1,3)`.",
    ),
    a(
        "function",
        Ty::Str,
        false,
        "Custom `fn::` function used to pre-process text.",
    ),
    COMMENT,
];
const FUNCTION_ATTRS: &[A] = &[
    a("name", Ty::Str, true, "Function name with or without the `fn::` prefix, e.g. `util::slug`. Changing it recreates the resource.").replaces(),
    a("args", Ty::List, false, "Parameters, e.g. `$name: string`."),
    a("returns", Ty::Str, false, "Return type."),
    a("body", Ty::Str, true, "Function body (the contents of `{ ... }`)."),
    PERMISSIONS,
    COMMENT,
];
const PARAM_ATTRS: &[A] = &[
    a(
        "name",
        Ty::Str,
        true,
        "Parameter name with or without the leading `$`. Changing it recreates the resource.",
    )
    .replaces(),
    a("value", Ty::Str, true, "SurrealQL expression for `VALUE`."),
    PERMISSIONS,
    COMMENT,
];
const USER_ATTRS: &[A] = &[
    LEVEL,
    NAME,
    a(
        "password",
        Ty::Str,
        false,
        "Plain password (hashed by SurrealDB). Exactly one of `password`/`passhash`.",
    )
    .sens(),
    a(
        "passhash",
        Ty::Str,
        false,
        "Pre-computed password hash. Exactly one of `password`/`passhash`.",
    )
    .sens(),
    a(
        "roles",
        Ty::List,
        true,
        "Roles, e.g. `OWNER`, `EDITOR`, `VIEWER`.",
    ),
    SESSION_DURATION,
    TOKEN_DURATION,
    COMMENT,
];
const ACCESS_ATTRS: &[A] = &[
    LEVEL,
    NAME,
    a(
        "spec",
        Ty::Str,
        true,
        "Raw clause following `TYPE`, e.g. `JWT ALGORITHM HS512 KEY '...'` or `RECORD SIGNUP (...) SIGNIN (...) WITH JWT ALGORITHM HS512 KEY '...'`.",
    )
    .sens(),
    a("authenticate", Ty::Str, false, "SurrealQL expression for `AUTHENTICATE`."),
    SESSION_DURATION,
    TOKEN_DURATION,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Namespace,
    Database,
    Table,
    Field,
    Index,
    Event,
    Analyzer,
    Function,
    Param,
    User,
    Access,
}

pub const ALL: [Kind; 11] = [
    Kind::Namespace,
    Kind::Database,
    Kind::Table,
    Kind::Field,
    Kind::Index,
    Kind::Event,
    Kind::Analyzer,
    Kind::Function,
    Kind::Param,
    Kind::User,
    Kind::Access,
];

pub trait StateExt {
    fn s(&self, k: &str) -> Option<&str>;
    fn b(&self, k: &str) -> Option<bool>;
    fn l(&self, k: &str) -> Vec<&str>;
    fn is_unknown(&self, k: &str) -> bool;
    fn is_null(&self, k: &str) -> bool;
}

impl StateExt for State {
    fn s(&self, k: &str) -> Option<&str> {
        match self.get(k) {
            Some(ValueAny::String(s)) => Some(s),
            _ => None,
        }
    }
    fn b(&self, k: &str) -> Option<bool> {
        match self.get(k) {
            Some(ValueAny::Bool(b)) => Some(*b),
            _ => None,
        }
    }
    fn l(&self, k: &str) -> Vec<&str> {
        match self.get(k) {
            Some(ValueAny::List(v)) => v
                .iter()
                .filter_map(|e| {
                    if let ValueAny::String(s) = e {
                        Some(s.as_str())
                    } else {
                        None
                    }
                })
                .collect(),
            _ => Vec::new(),
        }
    }
    fn is_unknown(&self, k: &str) -> bool {
        matches!(self.get(k), Some(ValueAny::Unknown))
    }
    fn is_null(&self, k: &str) -> bool {
        matches!(self.get(k), None | Some(ValueAny::Null))
    }
}

fn need<'a>(st: &'a State, k: &str) -> Result<&'a str, String> {
    st.s(k).ok_or_else(|| format!("`{k}` is required"))
}

/// Appends ` KW value` when the optional string attribute is set.
fn opt_lit(q: &mut String, kw: &str, v: Option<&str>) {
    if let Some(v) = v {
        q.push(' ');
        q.push_str(kw);
        q.push(' ');
        q.push_str(&lit(v));
    }
}

fn opt_raw(q: &mut String, kw: &str, v: Option<&str>) {
    if let Some(v) = v {
        q.push(' ');
        q.push_str(kw);
        q.push(' ');
        q.push_str(v);
    }
}

fn changefeed(q: &mut String, st: &State) {
    if let Some(cf) = st.s("changefeed") {
        q.push_str(" CHANGEFEED ");
        q.push_str(cf);
        if st.b("changefeed_include_original") == Some(true) {
            q.push_str(" INCLUDE ORIGINAL");
        }
    }
}

fn duration(q: &mut String, st: &State) {
    let (token, session) = (st.s("token_duration"), st.s("session_duration"));
    if token.is_none() && session.is_none() {
        return;
    }
    q.push_str(" DURATION");
    let mut sep = " ";
    if let Some(t) = token {
        q.push_str(sep);
        q.push_str("FOR TOKEN ");
        q.push_str(t);
        sep = ", ";
    }
    if let Some(s) = session {
        q.push_str(sep);
        q.push_str("FOR SESSION ");
        q.push_str(s);
    }
}

fn fn_name(st: &State) -> Result<&str, String> {
    let n = need(st, "name")?;
    let n = n.strip_prefix("fn::").unwrap_or(n);
    if is_path_name(n) {
        Ok(n)
    } else {
        Err(format!(
            "function name `{n}` must consist of `[A-Za-z0-9_]` segments joined by `::`"
        ))
    }
}

fn param_name(st: &State) -> Result<&str, String> {
    let n = need(st, "name")?;
    let n = n.strip_prefix('$').unwrap_or(n);
    if !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        Ok(n)
    } else {
        Err(format!("parameter name `{n}` must match `[A-Za-z0-9_]+`"))
    }
}

impl Kind {
    pub fn type_name(self) -> &'static str {
        match self {
            Kind::Namespace => "namespace",
            Kind::Database => "database",
            Kind::Table => "table",
            Kind::Field => "field",
            Kind::Index => "index",
            Kind::Event => "event",
            Kind::Analyzer => "analyzer",
            Kind::Function => "function",
            Kind::Param => "param",
            Kind::User => "user",
            Kind::Access => "access",
        }
    }

    fn keyword(self) -> &'static str {
        match self {
            Kind::Namespace => "NAMESPACE",
            Kind::Database => "DATABASE",
            Kind::Table => "TABLE",
            Kind::Field => "FIELD",
            Kind::Index => "INDEX",
            Kind::Event => "EVENT",
            Kind::Analyzer => "ANALYZER",
            Kind::Function => "FUNCTION",
            Kind::Param => "PARAM",
            Kind::User => "USER",
            Kind::Access => "ACCESS",
        }
    }

    fn doc(self) -> &'static str {
        match self {
            Kind::Namespace => {
                "Manages a SurrealDB namespace (`DEFINE NAMESPACE`). Requires root credentials."
            }
            Kind::Database => "Manages a database (`DEFINE DATABASE`) inside a namespace.",
            Kind::Table => "Manages a table (`DEFINE TABLE`).",
            Kind::Field => "Manages a field (`DEFINE FIELD`).",
            Kind::Index => "Manages an index (`DEFINE INDEX`).",
            Kind::Event => "Manages an event (`DEFINE EVENT`).",
            Kind::Analyzer => "Manages a full-text analyzer (`DEFINE ANALYZER`).",
            Kind::Function => "Manages a custom function (`DEFINE FUNCTION`).",
            Kind::Param => "Manages a global parameter (`DEFINE PARAM`).",
            Kind::User => {
                "Manages a system user (`DEFINE USER`) at root, namespace or database level."
            }
            Kind::Access => {
                "Manages an access method (`DEFINE ACCESS`) at root, namespace or database level."
            }
        }
    }

    pub fn attrs(self) -> &'static [A] {
        match self {
            Kind::Namespace => NAMESPACE_ATTRS,
            Kind::Database => DATABASE_ATTRS,
            Kind::Table => TABLE_ATTRS,
            Kind::Field => FIELD_ATTRS,
            Kind::Index => INDEX_ATTRS,
            Kind::Event => EVENT_ATTRS,
            Kind::Analyzer => ANALYZER_ATTRS,
            Kind::Function => FUNCTION_ATTRS,
            Kind::Param => PARAM_ATTRS,
            Kind::User => USER_ATTRS,
            Kind::Access => ACCESS_ATTRS,
        }
    }

    /// Attributes that, together with the scope, identify the definition.
    fn id_attrs(self) -> &'static [&'static str] {
        match self {
            Kind::Field | Kind::Index | Kind::Event => &["table", "name"],
            _ => &["name"],
        }
    }

    pub fn dynamic_scope(self) -> bool {
        matches!(self, Kind::User | Kind::Access)
    }

    /// Widest scope the kind can live in; decides which of `namespace` /
    /// `database` exist in the schema.
    fn max_scope(self) -> Scope {
        match self {
            Kind::Namespace => Scope::Root,
            Kind::Database => Scope::Ns,
            _ => Scope::Db,
        }
    }

    /// `None` while a dynamic scope (`level`) is unknown or invalid.
    pub fn scope(self, st: &State) -> Option<Scope> {
        match self {
            Kind::Namespace => Some(Scope::Root),
            Kind::Database => Some(Scope::Ns),
            Kind::User | Kind::Access => st.s("level").and_then(Scope::from_level),
            _ => Some(Scope::Db),
        }
    }

    pub fn schema(self) -> Schema {
        let mut attributes: HashMap<String, Attribute> = HashMap::new();
        let mut put =
            |name: &str, ty: AttributeType, c: AttributeConstraint, sensitive: bool, doc: &str| {
                attributes.insert(
                    name.to_owned(),
                    Attribute {
                        attr_type: ty,
                        description: Description::plain(doc),
                        constraint: c,
                        sensitive,
                        ..Default::default()
                    },
                );
            };
        put(
            "id",
            AttributeType::String,
            AttributeConstraint::Computed,
            false,
            "Identifier, usable with `tofu import`.",
        );
        put(
            "definition",
            AttributeType::String,
            AttributeConstraint::Computed,
            false,
            "Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.",
        );
        if self.max_scope() >= Scope::Ns {
            put(
                "namespace",
                AttributeType::String,
                AttributeConstraint::OptionalComputed,
                false,
                "Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.",
            );
        }
        if self.max_scope() >= Scope::Db {
            put(
                "database",
                AttributeType::String,
                AttributeConstraint::OptionalComputed,
                false,
                "Database. Defaults to the provider `database`. Changing it recreates the resource.",
            );
        }
        for at in self.attrs() {
            let ty = match at.ty {
                Ty::Str => AttributeType::String,
                Ty::Bool => AttributeType::Bool,
                Ty::List => AttributeType::List(Box::new(AttributeType::String)),
            };
            let c = if at.required {
                AttributeConstraint::Required
            } else {
                AttributeConstraint::Optional
            };
            put(at.name, ty, c, at.sensitive, at.doc);
        }
        Schema {
            version: 1,
            block: Block {
                version: 1,
                attributes,
                description: Description::plain(self.doc()),
                ..Default::default()
            },
        }
    }

    pub fn empty_state(self) -> State {
        let mut st = State::new();
        for k in ["id", "definition", "namespace", "database"] {
            st.insert(k.into(), ValueAny::Null);
        }
        if self.max_scope() < Scope::Ns {
            st.remove("namespace");
        }
        if self.max_scope() < Scope::Db {
            st.remove("database");
        }
        for at in self.attrs() {
            st.insert(at.name.into(), ValueAny::Null);
        }
        st
    }

    /// Attributes whose change requires replacement.
    pub fn force_new(self) -> impl Iterator<Item = &'static str> {
        let scope = (self.max_scope() >= Scope::Ns).then_some("namespace");
        let db = (self.max_scope() >= Scope::Db).then_some("database");
        scope
            .into_iter()
            .chain(db)
            .chain(self.attrs().iter().filter(|a| a.force_new).map(|a| a.name))
    }

    /// Attributes that practitioners can set (everything except computed ones).
    pub fn config_attrs(self) -> impl Iterator<Item = &'static str> {
        let ns = (self.max_scope() >= Scope::Ns).then_some("namespace");
        let db = (self.max_scope() >= Scope::Db).then_some("database");
        ns.into_iter()
            .chain(db)
            .chain(self.attrs().iter().map(|a| a.name))
    }

    /// Validation of the practitioner's configuration. Unknown values are skipped.
    pub fn validate(self, cfg: &State) -> Vec<(&'static str, String)> {
        let mut errs = Vec::new();
        let known = |k: &str| !cfg.is_unknown(k);

        if self.dynamic_scope() && known("level") {
            match cfg.s("level") {
                None => {}
                Some(l) => match Scope::from_level(l) {
                    None => errs.push((
                        "level",
                        format!("must be `root`, `namespace` or `database`, got `{l}`"),
                    )),
                    Some(sc) => {
                        if sc < Scope::Ns && !cfg.is_null("namespace") && known("namespace") {
                            errs.push(("namespace", format!("not allowed for level `{l}`")));
                        }
                        if sc < Scope::Db && !cfg.is_null("database") && known("database") {
                            errs.push(("database", format!("not allowed for level `{l}`")));
                        }
                    }
                },
            }
        }

        match self {
            Kind::Table => {
                let ty = cfg.s("type").map(str::to_ascii_lowercase);
                if let Some(t) = &ty
                    && !matches!(t.as_str(), "normal" | "any" | "relation")
                {
                    errs.push((
                        "type",
                        format!("must be `normal`, `any` or `relation`, got `{t}`"),
                    ));
                }
                if known("type") && ty.as_deref() != Some("relation") {
                    for k in ["relation_from", "relation_to", "enforced"] {
                        if !cfg.is_null(k) && known(k) {
                            errs.push((k, "requires `type = \"relation\"`".into()));
                        }
                    }
                }
                if cfg.s("changefeed").is_none()
                    && cfg.b("changefeed_include_original") == Some(true)
                    && known("changefeed")
                {
                    errs.push((
                        "changefeed_include_original",
                        "requires `changefeed`".into(),
                    ));
                }
            }
            Kind::Database => {
                if cfg.s("changefeed").is_none()
                    && cfg.b("changefeed_include_original") == Some(true)
                    && known("changefeed")
                {
                    errs.push((
                        "changefeed_include_original",
                        "requires `changefeed`".into(),
                    ));
                }
            }
            Kind::Field => {
                if cfg.s("type").is_none() && cfg.b("flexible") == Some(true) && known("type") {
                    errs.push(("flexible", "requires `type`".into()));
                }
                if cfg.s("default").is_none()
                    && cfg.b("default_always") == Some(true)
                    && known("default")
                {
                    errs.push(("default_always", "requires `default`".into()));
                }
            }
            Kind::Index => {
                if cfg.b("unique") == Some(true) && cfg.s("options").is_some() {
                    errs.push(("options", "cannot be combined with `unique = true`".into()));
                }
                if let Some(ValueAny::List(l)) = cfg.get("fields")
                    && l.is_empty()
                {
                    errs.push(("fields", "must not be empty".into()));
                }
            }
            Kind::User => {
                if known("password")
                    && known("passhash")
                    && cfg.s("password").is_some() == cfg.s("passhash").is_some()
                {
                    errs.push((
                        "password",
                        "exactly one of `password` or `passhash` must be set".into(),
                    ));
                }
                for r in cfg.l("roles") {
                    if r.is_empty() || !r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                        errs.push(("roles", format!("invalid role `{r}`")));
                    }
                }
                if let Some(ValueAny::List(l)) = cfg.get("roles")
                    && l.is_empty()
                {
                    errs.push(("roles", "must not be empty".into()));
                }
            }
            Kind::Function => {
                if known("name")
                    && let Err(e) = fn_name(cfg)
                {
                    errs.push(("name", e));
                }
            }
            Kind::Param => {
                if known("name")
                    && let Err(e) = param_name(cfg)
                {
                    errs.push(("name", e));
                }
            }
            _ => {}
        }
        errs
    }

    /// The `DEFINE` statement. `overwrite` renders `OVERWRITE` (used on update).
    pub fn render(self, st: &State, overwrite: bool) -> Result<String, String> {
        let mut q = format!("DEFINE {}", self.keyword());
        if overwrite {
            q.push_str(" OVERWRITE");
        }
        let level = |st: &State| {
            let sc = self
                .scope(st)
                .ok_or("`level` must be `root`, `namespace` or `database`")?;
            Ok::<_, String>(sc.keyword())
        };
        match self {
            Kind::Namespace => {
                q.push(' ');
                q.push_str(&ident(need(st, "name")?));
                opt_lit(&mut q, "COMMENT", st.s("comment"));
            }
            Kind::Database => {
                q.push(' ');
                q.push_str(&ident(need(st, "name")?));
                changefeed(&mut q, st);
                opt_lit(&mut q, "COMMENT", st.s("comment"));
            }
            Kind::Table => {
                q.push(' ');
                q.push_str(&ident(need(st, "name")?));
                if st.b("drop") == Some(true) {
                    q.push_str(" DROP");
                }
                match st.b("schemafull") {
                    Some(true) => q.push_str(" SCHEMAFULL"),
                    Some(false) => q.push_str(" SCHEMALESS"),
                    None => {}
                }
                if let Some(t) = st.s("type") {
                    q.push_str(" TYPE ");
                    q.push_str(&t.to_ascii_uppercase());
                    if t.eq_ignore_ascii_case("relation") {
                        for (kw, key) in [("IN", "relation_from"), ("OUT", "relation_to")] {
                            let v = st.l(key);
                            if !v.is_empty() {
                                q.push(' ');
                                q.push_str(kw);
                                q.push(' ');
                                q.push_str(
                                    &v.iter().map(|t| ident(t)).collect::<Vec<_>>().join(" | "),
                                );
                            }
                        }
                        if st.b("enforced") == Some(true) {
                            q.push_str(" ENFORCED");
                        }
                    }
                }
                opt_raw(&mut q, "AS", st.s("view"));
                changefeed(&mut q, st);
                opt_raw(&mut q, "PERMISSIONS", st.s("permissions"));
                opt_lit(&mut q, "COMMENT", st.s("comment"));
            }
            Kind::Field => {
                q.push(' ');
                q.push_str(need(st, "name")?);
                q.push_str(" ON TABLE ");
                q.push_str(&ident(need(st, "table")?));
                if st.b("flexible") == Some(true) {
                    q.push_str(" FLEXIBLE");
                }
                opt_raw(&mut q, "TYPE", st.s("type"));
                if let Some(d) = st.s("default") {
                    q.push_str(if st.b("default_always") == Some(true) {
                        " DEFAULT ALWAYS "
                    } else {
                        " DEFAULT "
                    });
                    q.push_str(d);
                }
                if st.b("readonly") == Some(true) {
                    q.push_str(" READONLY");
                }
                opt_raw(&mut q, "VALUE", st.s("value"));
                opt_raw(&mut q, "ASSERT", st.s("assert"));
                opt_raw(&mut q, "PERMISSIONS", st.s("permissions"));
                opt_lit(&mut q, "COMMENT", st.s("comment"));
            }
            Kind::Index => {
                q.push(' ');
                q.push_str(&ident(need(st, "name")?));
                q.push_str(" ON TABLE ");
                q.push_str(&ident(need(st, "table")?));
                let fields = st.l("fields");
                if fields.is_empty() {
                    return Err("`fields` must not be empty".into());
                }
                q.push_str(" FIELDS ");
                q.push_str(&fields.join(", "));
                if st.b("unique") == Some(true) {
                    q.push_str(" UNIQUE");
                }
                if let Some(o) = st.s("options") {
                    q.push(' ');
                    q.push_str(o);
                }
                opt_lit(&mut q, "COMMENT", st.s("comment"));
            }
            Kind::Event => {
                q.push(' ');
                q.push_str(&ident(need(st, "name")?));
                q.push_str(" ON TABLE ");
                q.push_str(&ident(need(st, "table")?));
                q.push_str(" WHEN ");
                q.push_str(need(st, "when")?);
                q.push_str(" THEN ");
                q.push_str(need(st, "then")?);
                opt_lit(&mut q, "COMMENT", st.s("comment"));
            }
            Kind::Analyzer => {
                q.push(' ');
                q.push_str(&ident(need(st, "name")?));
                opt_raw(&mut q, "FUNCTION", st.s("function"));
                for (kw, key) in [("TOKENIZERS", "tokenizers"), ("FILTERS", "filters")] {
                    let v = st.l(key);
                    if !v.is_empty() {
                        q.push(' ');
                        q.push_str(kw);
                        q.push(' ');
                        q.push_str(&v.join(", "));
                    }
                }
                opt_lit(&mut q, "COMMENT", st.s("comment"));
            }
            Kind::Function => {
                q.push_str(" fn::");
                q.push_str(fn_name(st)?);
                q.push('(');
                q.push_str(&st.l("args").join(", "));
                q.push(')');
                opt_raw(&mut q, "->", st.s("returns"));
                q.push_str(" { ");
                q.push_str(need(st, "body")?);
                q.push_str(" }");
                opt_lit(&mut q, "COMMENT", st.s("comment"));
                opt_raw(&mut q, "PERMISSIONS", st.s("permissions"));
            }
            Kind::Param => {
                q.push_str(" $");
                q.push_str(param_name(st)?);
                q.push_str(" VALUE ");
                q.push_str(need(st, "value")?);
                opt_lit(&mut q, "COMMENT", st.s("comment"));
                opt_raw(&mut q, "PERMISSIONS", st.s("permissions"));
            }
            Kind::User => {
                q.push(' ');
                q.push_str(&ident(need(st, "name")?));
                q.push_str(" ON ");
                q.push_str(level(st)?);
                match (st.s("password"), st.s("passhash")) {
                    (Some(p), None) => opt_lit(&mut q, "PASSWORD", Some(p)),
                    (None, Some(h)) => opt_lit(&mut q, "PASSHASH", Some(h)),
                    _ => return Err("exactly one of `password` or `passhash` must be set".into()),
                }
                let roles = st.l("roles");
                if roles.is_empty() {
                    return Err("`roles` must not be empty".into());
                }
                q.push_str(" ROLES ");
                q.push_str(&roles.join(", "));
                duration(&mut q, st);
                opt_lit(&mut q, "COMMENT", st.s("comment"));
            }
            Kind::Access => {
                q.push(' ');
                q.push_str(&ident(need(st, "name")?));
                q.push_str(" ON ");
                q.push_str(level(st)?);
                q.push_str(" TYPE ");
                q.push_str(need(st, "spec")?);
                opt_raw(&mut q, "AUTHENTICATE", st.s("authenticate"));
                duration(&mut q, st);
            }
        }
        Ok(q)
    }

    pub fn remove(self, st: &State) -> Result<String, String> {
        let mut q = format!("REMOVE {} IF EXISTS", self.keyword());
        match self {
            Kind::Namespace | Kind::Database | Kind::Table | Kind::Analyzer => {
                q.push(' ');
                q.push_str(&ident(need(st, "name")?));
            }
            Kind::Field => {
                q.push(' ');
                q.push_str(need(st, "name")?);
                q.push_str(" ON TABLE ");
                q.push_str(&ident(need(st, "table")?));
            }
            Kind::Index | Kind::Event => {
                q.push(' ');
                q.push_str(&ident(need(st, "name")?));
                q.push_str(" ON TABLE ");
                q.push_str(&ident(need(st, "table")?));
            }
            Kind::Function => {
                q.push_str(" fn::");
                q.push_str(fn_name(st)?);
            }
            Kind::Param => {
                q.push_str(" $");
                q.push_str(param_name(st)?);
            }
            Kind::User | Kind::Access => {
                let sc = self
                    .scope(st)
                    .ok_or("`level` must be `root`, `namespace` or `database`")?;
                q.push(' ');
                q.push_str(&ident(need(st, "name")?));
                q.push_str(" ON ");
                q.push_str(sc.keyword());
            }
        }
        Ok(q)
    }

    /// `(INFO statement, section, key)`: the definition is
    /// `INFO FOR ...` -> `section` -> `key`.
    pub fn lookup(self, st: &State) -> Result<(String, &'static str, String), String> {
        let name = need(st, "name")?;
        let table_info =
            |st: &State| Ok::<_, String>(format!("INFO FOR TABLE {}", ident(need(st, "table")?)));
        Ok(match self {
            Kind::Namespace => ("INFO FOR ROOT".into(), "namespaces", name.into()),
            Kind::Database => ("INFO FOR NS".into(), "databases", name.into()),
            Kind::Table => ("INFO FOR DB".into(), "tables", name.into()),
            Kind::Field => (table_info(st)?, "fields", name.into()),
            Kind::Index => (table_info(st)?, "indexes", name.into()),
            Kind::Event => (table_info(st)?, "events", name.into()),
            Kind::Analyzer => ("INFO FOR DB".into(), "analyzers", name.into()),
            Kind::Function => ("INFO FOR DB".into(), "functions", fn_name(st)?.into()),
            Kind::Param => ("INFO FOR DB".into(), "params", param_name(st)?.into()),
            Kind::User | Kind::Access => {
                let sc = self
                    .scope(st)
                    .ok_or("`level` must be `root`, `namespace` or `database`")?;
                let target = match sc {
                    Scope::Root => "INFO FOR ROOT",
                    Scope::Ns => "INFO FOR NS",
                    Scope::Db => "INFO FOR DB",
                };
                let section = if self == Kind::User {
                    "users"
                } else {
                    "accesses"
                };
                (target.into(), section, name.into())
            }
        })
    }

    /// Identifier: `[level/][namespace/][database/]<id attrs...>`.
    pub fn id(self, st: &State) -> Option<String> {
        let sc = self.scope(st)?;
        let mut parts: Vec<&str> = Vec::new();
        if self.dynamic_scope() {
            parts.push(st.s("level")?);
        }
        if sc >= Scope::Ns {
            parts.push(st.s("namespace")?);
        }
        if sc >= Scope::Db {
            parts.push(st.s("database")?);
        }
        for k in self.id_attrs() {
            parts.push(st.s(k)?);
        }
        Some(parts.join("/"))
    }

    /// Human-readable shape of [`Kind::id`] for the docs.
    pub fn id_format(self) -> String {
        if self.dynamic_scope() {
            return "level/[namespace/[database/]]name".into();
        }
        let mut parts: Vec<&str> = Vec::new();
        if self.max_scope() >= Scope::Ns {
            parts.push("namespace");
        }
        if self.max_scope() >= Scope::Db {
            parts.push("database");
        }
        parts.extend(self.id_attrs());
        parts.join("/")
    }

    /// Inverse of [`Kind::id`]; the returned state only has identity attributes set.
    pub fn import_state(self, id: &str) -> Result<State, String> {
        let mut st = self.empty_state();
        let mut parts = id.split('/');
        let mut take = |what: &str| {
            parts
                .next()
                .map(str::to_owned)
                .ok_or_else(|| format!("import id `{id}` is missing `{what}`"))
        };
        if self.dynamic_scope() {
            st.insert("level".into(), ValueAny::String(take("level")?));
        }
        let sc = self
            .scope(&st)
            .ok_or("import id must start with `root`, `namespace` or `database`")?;
        if sc >= Scope::Ns {
            st.insert("namespace".into(), ValueAny::String(take("namespace")?));
        }
        if sc >= Scope::Db {
            st.insert("database".into(), ValueAny::String(take("database")?));
        }
        for k in self.id_attrs() {
            st.insert((*k).into(), ValueAny::String(take(k)?));
        }
        if parts.next().is_some() {
            return Err(format!("import id `{id}` has too many segments"));
        }
        Ok(st)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(pairs: &[(&str, ValueAny)]) -> State {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }
    fn s(v: &str) -> ValueAny {
        ValueAny::String(v.into())
    }
    fn list(v: &[&str]) -> ValueAny {
        ValueAny::List(v.iter().map(|x| s(x)).collect())
    }

    #[test]
    fn table_relation() {
        let t = st(&[
            ("name", s("likes")),
            ("type", s("relation")),
            ("relation_from", list(&["person", "bot"])),
            ("relation_to", list(&["post"])),
            ("enforced", ValueAny::Bool(true)),
            ("schemafull", ValueAny::Bool(true)),
            ("comment", s("it's")),
        ]);
        assert_eq!(
            Kind::Table.render(&t, false).unwrap(),
            "DEFINE TABLE `likes` SCHEMAFULL TYPE RELATION IN `person` | `bot` OUT `post` ENFORCED COMMENT 'it\\'s'"
        );
    }

    #[test]
    fn user_and_roles() {
        let u = st(&[
            ("level", s("namespace")),
            ("name", s("bob")),
            ("password", s("p'w")),
            ("roles", list(&["VIEWER", "EDITOR"])),
            ("token_duration", s("1h")),
            ("session_duration", s("6h")),
        ]);
        assert_eq!(
            Kind::User.render(&u, true).unwrap(),
            "DEFINE USER OVERWRITE `bob` ON NAMESPACE PASSWORD 'p\\'w' ROLES VIEWER, EDITOR DURATION FOR TOKEN 1h, FOR SESSION 6h"
        );
        assert_eq!(
            Kind::User.remove(&u).unwrap(),
            "REMOVE USER IF EXISTS `bob` ON NAMESPACE"
        );
    }

    #[test]
    fn function_name_prefix_is_optional() {
        let f = st(&[
            ("name", s("fn::util::slug")),
            ("args", list(&["$s: string"])),
            ("body", s("RETURN $s;")),
        ]);
        assert_eq!(
            Kind::Function.render(&f, false).unwrap(),
            "DEFINE FUNCTION fn::util::slug($s: string) { RETURN $s; }"
        );
        assert_eq!(Kind::Function.lookup(&f).unwrap().2, "util::slug");
    }

    #[test]
    fn invalid_function_name_is_rejected() {
        let f = st(&[("name", s("a b")), ("body", s("1"))]);
        assert!(Kind::Function.render(&f, false).is_err());
    }

    #[test]
    fn id_roundtrip() {
        let mut t = Kind::Field.import_state("ns/db/user/address.city").unwrap();
        assert_eq!(t["table"], s("user"));
        assert_eq!(t["name"], s("address.city"));
        assert_eq!(
            Kind::Field.id(&t).as_deref(),
            Some("ns/db/user/address.city")
        );
        t.insert("namespace".into(), ValueAny::Null);
        assert_eq!(Kind::Field.id(&t), None);
        assert!(Kind::Field.import_state("ns/db/user").is_err());
        assert!(Kind::Field.import_state("ns/db/user/a/b").is_err());

        let u = Kind::User.import_state("root/admin").unwrap();
        assert_eq!(Kind::User.id(&u).as_deref(), Some("root/admin"));
    }

    #[test]
    fn index_validation() {
        let i = st(&[
            ("unique", ValueAny::Bool(true)),
            ("options", s("HNSW DIMENSION 3")),
        ]);
        assert_eq!(Kind::Index.validate(&i).len(), 1);
    }
}
