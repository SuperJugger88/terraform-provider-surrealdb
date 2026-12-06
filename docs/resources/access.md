---
page_title: "surrealdb_access"
description: |-
  Manages an access method (`DEFINE ACCESS`) at root, namespace or database level.
---

# surrealdb_access

Manages an access method (`DEFINE ACCESS`) at root, namespace or database level.

## Example Usage

```terraform
resource "surrealdb_access" "api" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  level     = "database"
  name      = "api"
  spec      = "JWT ALGORITHM HS512 KEY '${var.jwt_key}'"
}
```

## Schema

### Required

- `level` (String) `root`, `namespace` or `database`. Changing it recreates the resource.
- `name` (String) Name of the definition. Changing it recreates the resource.
- `spec` (String, Sensitive) Raw clause following `TYPE`, e.g. `JWT ALGORITHM HS512 KEY '...'` or `RECORD SIGNUP (...) SIGNIN (...) WITH JWT ALGORITHM HS512 KEY '...'`.

### Optional

- `authenticate` (String) SurrealQL expression for `AUTHENTICATE`.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.
- `session_duration` (String) Session duration, e.g. `6h`.
- `token_duration` (String) Token duration, e.g. `1h`.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_access.example level/[namespace/[database/]]name
```
