---
page_title: "surrealdb_database"
description: |-
  Manages a database (`DEFINE DATABASE`) inside a namespace.
---

# surrealdb_database

Manages a database (`DEFINE DATABASE`) inside a namespace.

## Example Usage

```terraform
resource "surrealdb_database" "main" {
  namespace  = surrealdb_namespace.app.name
  name       = "main"
  changefeed = "7d"
}
```

## Schema

### Required

- `name` (String) Name of the definition. Changing it recreates the resource.

### Optional

- `changefeed` (String) Change feed retention duration, e.g. `1h`.
- `changefeed_include_original` (Boolean) Add `INCLUDE ORIGINAL` to the change feed. Requires `changefeed`.
- `comment` (String) Comment stored with the definition.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_database.example namespace/name
```
