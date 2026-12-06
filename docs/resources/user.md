---
page_title: "surrealdb_user"
description: |-
  Manages a system user (`DEFINE USER`) at root, namespace or database level.
---

# surrealdb_user

Manages a system user (`DEFINE USER`) at root, namespace or database level.

## Example Usage

```terraform
resource "surrealdb_user" "ci" {
  level     = "database"
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  name      = "ci"
  password  = var.ci_password
  roles     = ["EDITOR"]
}
```

## Schema

### Required

- `level` (String) `root`, `namespace` or `database`. Changing it recreates the resource.
- `name` (String) Name of the definition. Changing it recreates the resource.
- `roles` (List of String) Roles, e.g. `OWNER`, `EDITOR`, `VIEWER`.

### Optional

- `comment` (String) Comment stored with the definition.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.
- `passhash` (String, Sensitive) Pre-computed password hash. Exactly one of `password`/`passhash`.
- `password` (String, Sensitive) Plain password (hashed by SurrealDB). Exactly one of `password`/`passhash`.
- `session_duration` (String) Session duration, e.g. `6h`.
- `token_duration` (String) Token duration, e.g. `1h`.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_user.example level/[namespace/[database/]]name
```
