---
page_title: "surrealdb_record"
description: |-
  Manages one record (`CREATE`/`UPSERT ... CONTENT`) so that seed data can live in the configuration. `definition` holds the stored record as JSON, so changes made outside of OpenTofu are reverted on the next apply.
---

# surrealdb_record

Manages one record (`CREATE`/`UPSERT ... CONTENT`) so that seed data can live in the configuration. `definition` holds the stored record as JSON, so changes made outside of OpenTofu are reverted on the next apply.

## Example Usage

```terraform
resource "surrealdb_record" "admin" {
  table   = surrealdb_table.user.name
  key     = "admin"
  content = "{ email: 'admin@example.com' }"
  # The table is schemafull: the record needs the field to exist first.
  depends_on = [surrealdb_field.email]
}
```

## Schema

### Required

- `content` (String) SurrealQL object that is the whole record, e.g. `{ name: 'Alice', age: 30 }`.
- `key` (String) Record id within the table (always a string id). Changing it recreates the resource.
- `table` (String) Table the definition belongs to. Changing it recreates the resource.

### Optional

- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_record.example namespace/database/table/key
```
