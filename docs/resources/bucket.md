---
page_title: "surrealdb_bucket"
description: |-
  Manages a file bucket (`DEFINE BUCKET`). Requires SurrealDB 4.0, or 3.x with `--allow-experimental files`.
---

# surrealdb_bucket

Manages a file bucket (`DEFINE BUCKET`). Requires SurrealDB 4.0, or 3.x with `--allow-experimental files`.

## Example Usage

```terraform
# SurrealDB 4.0 (3.x needs `--allow-experimental files`)
resource "surrealdb_bucket" "uploads" {
  namespace   = surrealdb_namespace.app.name
  database    = surrealdb_database.main.name
  name        = "uploads"
  backend     = "memory"
  permissions = "FULL"
}
```

## Schema

### Required

- `backend` (String) Storage backend, e.g. `memory`, `file:/data/bucket` or `global://`. Changing it recreates the resource.
- `name` (String) Name of the definition. Changing it recreates the resource.

### Optional

- `comment` (String) Comment stored with the definition.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.
- `permissions` (String) SurrealQL following `PERMISSIONS`: `NONE`, `FULL` or e.g. `FOR select WHERE published = true, FOR create, update, delete NONE`.
- `readonly` (Boolean) Render `READONLY`.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_bucket.example namespace/database/name
```
