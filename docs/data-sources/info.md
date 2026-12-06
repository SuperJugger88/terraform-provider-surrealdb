---
page_title: "surrealdb_info (Data Source)"
description: |-
  Reads `INFO FOR ROOT|NS|DB|TABLE`: the definitions that exist on the server.
---

# surrealdb_info (Data Source)

Reads `INFO FOR ROOT|NS|DB|TABLE`: the definitions that exist on the server.

## Example Usage

```terraform
data "surrealdb_info" "db" {
  level = "database"
  # Without depends_on the read happens at plan time, before the tables exist; list every
  # resource that creates a table so the output is the same on the first apply and on the next plan.
  depends_on = [surrealdb_table.user, surrealdb_table.follows, surrealdb_query.seed]
}

output "tables" {
  value = keys(jsondecode(data.surrealdb_info.db.result).tables)
}
```

## Schema

### Required

- `level` (String) `root`, `namespace`, `database` or `table`.

### Optional

- `database` (String) Database (levels `database`, `table`). Defaults to the provider `database`.
- `namespace` (String) Namespace (levels `namespace`, `database`, `table`). Defaults to the provider `namespace`.
- `table` (String) Table; required for level `table`.

### Read-Only

- `id` (String) Identifier of this read.
- `result` (String) JSON object returned by `INFO FOR ...`; use `jsondecode`.

