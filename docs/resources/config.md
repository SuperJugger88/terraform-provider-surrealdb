---
page_title: "surrealdb_config"
description: |-
  Manages the database GraphQL configuration (`DEFINE CONFIG GRAPHQL`); one per database. Destroying it needs SurrealDB 3.0 or newer.
---

# surrealdb_config

Manages the database GraphQL configuration (`DEFINE CONFIG GRAPHQL`); one per database. Destroying it needs SurrealDB 3.0 or newer.

## Example Usage

```terraform
# One per database. Destroying it needs SurrealDB 3.0+.
resource "surrealdb_config" "graphql" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  tables    = "AUTO"
  functions = "AUTO"
}
```

## Schema

### Optional

- `complexity` (Number) Maximum query complexity.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `depth` (Number) Maximum query depth.
- `functions` (String) Raw clause after `FUNCTIONS`: `AUTO`, `NONE`, `INCLUDE [fn::a]` or `EXCLUDE [fn::a]`.
- `introspection` (String) Raw clause after `INTROSPECTION`: `AUTO` or `NONE`.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.
- `tables` (String) Raw clause after `TABLES`: `AUTO`, `NONE`, `INCLUDE a, b` or `EXCLUDE a`.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_config.example namespace/database
```
