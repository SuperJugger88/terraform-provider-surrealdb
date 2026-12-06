---
page_title: "surrealdb_query (Data Source)"
description: |-
  Runs a SurrealQL query on every read and exposes the results.
---

# surrealdb_query (Data Source)

Runs a SurrealQL query on every read and exposes the results.

## Example Usage

```terraform
data "surrealdb_query" "count" {
  query = "SELECT count() FROM user GROUP ALL;"
  # Without depends_on the query runs at plan time, before the table and its records exist.
  depends_on = [surrealdb_record.admin]
}

output "user_count" {
  value = jsondecode(data.surrealdb_query.count.result)[0]
}
```

## Schema

### Required

- `query` (String) SurrealQL to run; should be read-only.

### Optional

- `database` (String) Database to run in. Defaults to the provider `database`.
- `namespace` (String) Namespace to run in. Defaults to the provider `namespace`; unset and no default means no `USE`.

### Read-Only

- `id` (String) Identifier of this read.
- `result` (String) JSON array with one result per statement; use `jsondecode`.

