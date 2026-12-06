---
page_title: "SurrealDB Provider"
description: |-
  Manage SurrealDB (v2+) namespaces, databases, schema, users and access methods over the HTTP API. Every connection setting can also come from a SURREALDB_* environment variable.
---

# SurrealDB Provider

Manage SurrealDB (v2+) namespaces, databases, schema, users and access methods over the HTTP API. Every connection setting can also come from a SURREALDB_* environment variable.

## Example Usage

```terraform
provider "surrealdb" {
  endpoint  = "https://surreal.example.com"
  username  = "root"
  password  = var.surreal_root_password
  namespace = "app"
  database  = "main"
}
```

## Schema

### Optional

- `auth_level` (String) Level of the credentials: `root` (default), `namespace` or `database`. Env: SURREALDB_AUTH_LEVEL.
- `ca_cert` (String) PEM CA bundle to trust in addition to the system roots (private CA, AWS Private CA, internal GCP CA). Env: SURREALDB_CA_CERT.
- `database` (String) Default database for database scoped resources. With `auth_level = "database"` it is also the database the credentials belong to. Env: SURREALDB_DATABASE.
- `endpoint` (String) Server URL (http, https, ws or wss). Env: SURREALDB_URL.
- `extra_headers` (Map of String, Sensitive) Additional HTTP headers sent with every request, e.g. `Proxy-Authorization` for GCP IAP, or `X-Api-Key` for an API gateway in front of SurrealDB. Values are treated as sensitive on the wire.
- `insecure_skip_verify` (Boolean) Skip TLS certificate verification. Env: SURREALDB_INSECURE_SKIP_VERIFY.
- `namespace` (String) Default namespace for namespace/database scoped resources. With `auth_level` other than `root` it is also the namespace the credentials belong to. Env: SURREALDB_NAMESPACE.
- `password` (String, Sensitive) Env: SURREALDB_PASSWORD.
- `retries` (Number) Retries with exponential backoff on connection errors and HTTP 502/503/504 (load balancers and ingresses warming up). Default 3.
- `timeout_seconds` (Number) Per-request timeout. Default 120.
- `token` (String, Sensitive) Bearer token; takes precedence over username/password. Env: SURREALDB_TOKEN.
- `username` (String) Env: SURREALDB_USERNAME.

## Notes

- Resources that rely on the provider `namespace`/`database` defaults have no dependency on the `surrealdb_namespace`/`surrealdb_database` resources (SurrealDB creates both implicitly on first use). Reference them explicitly (`namespace = surrealdb_namespace.app.name`) or use `depends_on`.
- See the guides for [GCP and AWS](guides/gcp-aws.md) connectivity.
