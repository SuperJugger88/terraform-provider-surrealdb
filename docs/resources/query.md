---
page_title: "surrealdb_query"
description: |-
  Runs arbitrary SurrealQL. `up` runs on create, `down` (optional) on destroy. Any change to `up`, `namespace`, `database` or `triggers` re-runs it by recreating the resource. Statements should be idempotent (`... IF NOT EXISTS`, `UPSERT`) or `down` must undo them.
---

# surrealdb_query

Runs arbitrary SurrealQL. `up` runs on create, `down` (optional) on destroy. Any change to `up`, `namespace`, `database` or `triggers` re-runs it by recreating the resource. Statements should be idempotent (`... IF NOT EXISTS`, `UPSERT`) or `down` must undo them.

## Example Usage

```terraform
resource "surrealdb_query" "seed" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  up        = "CREATE settings:default SET theme = 'dark';"
  down      = "DELETE settings:default;"
  triggers  = { version = "1" }
}
```

## Schema

### Required

- `up` (String) SurrealQL run on create.

### Optional

- `database` (String) Database to run in. Defaults to the provider `database`.
- `down` (String) SurrealQL run on destroy.
- `namespace` (String) Namespace to run in. Defaults to the provider `namespace`; unset and no default means no `USE`.
- `triggers` (Map of String) Arbitrary values; changing any of them re-runs `up`.

### Read-Only

- `id` (String) Unique id of this execution.
- `result` (String) JSON array with one result per statement of `up`; use `jsondecode`.

