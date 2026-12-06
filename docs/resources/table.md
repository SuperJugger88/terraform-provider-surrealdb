---
page_title: "surrealdb_table"
description: |-
  Manages a table (`DEFINE TABLE`).
---

# surrealdb_table

Manages a table (`DEFINE TABLE`).

## Example Usage

```terraform
resource "surrealdb_table" "user" {
  namespace   = surrealdb_namespace.app.name
  database    = surrealdb_database.main.name
  name        = "user"
  schemafull  = true
  permissions = "FOR select WHERE id = $auth.id, FOR create, update, delete NONE"
}

resource "surrealdb_table" "follows" {
  namespace     = surrealdb_namespace.app.name
  database      = surrealdb_database.main.name
  name          = "follows"
  type          = "relation"
  relation_from = ["user"]
  relation_to   = ["user"]
  enforced      = true
}
```

## Schema

### Required

- `name` (String) Name of the definition. Changing it recreates the resource.

### Optional

- `changefeed` (String) Change feed retention duration, e.g. `1h`.
- `changefeed_include_original` (Boolean) Add `INCLUDE ORIGINAL` to the change feed. Requires `changefeed`.
- `comment` (String) Comment stored with the definition.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `drop` (Boolean) Render `DROP` (table only receives change feed data).
- `enforced` (Boolean) Render `ENFORCED` (relation endpoints must exist). Requires `type = "relation"`.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.
- `permissions` (String) SurrealQL following `PERMISSIONS`: `NONE`, `FULL` or e.g. `FOR select WHERE published = true, FOR create, update, delete NONE`.
- `relation_from` (List of String) Tables allowed on the `IN` side. Requires `type = "relation"`.
- `relation_to` (List of String) Tables allowed on the `OUT` side. Requires `type = "relation"`.
- `schemafull` (Boolean) `true` renders SCHEMAFULL, `false` SCHEMALESS; unset leaves the server default.
- `type` (String) `normal`, `any` or `relation`.
- `view` (String) SurrealQL `SELECT ...` that defines a view table (rendered after `AS`).

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_table.example namespace/database/name
```
