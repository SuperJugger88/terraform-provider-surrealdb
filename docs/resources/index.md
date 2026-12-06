---
page_title: "surrealdb_index"
description: |-
  Manages an index (`DEFINE INDEX`).
---

# surrealdb_index

Manages an index (`DEFINE INDEX`).

## Example Usage

```terraform
resource "surrealdb_index" "email" {
  table  = surrealdb_table.user.name
  name   = "user_email"
  fields = [surrealdb_field.email.name]
  unique = true
}
```

## Schema

### Required

- `fields` (List of String) Indexed fields (SurrealQL idioms).
- `name` (String) Name of the definition. Changing it recreates the resource.
- `table` (String) Table the definition belongs to. Changing it recreates the resource.

### Optional

- `comment` (String) Comment stored with the definition.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.
- `options` (String) Raw index type clause, e.g. `SEARCH ANALYZER ascii BM25 HIGHLIGHTS`, `HNSW DIMENSION 4 DIST COSINE`. Mutually exclusive with `unique`.
- `unique` (Boolean) Render `UNIQUE`. Mutually exclusive with `options`.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_index.example namespace/database/table/name
```
