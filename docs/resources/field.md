---
page_title: "surrealdb_field"
description: |-
  Manages a field (`DEFINE FIELD`). On SurrealDB 4, changing a field of a SCHEMAFULL table that already has rows is rejected unless the new definition accepts every previous value; for such migrations (`MIGRATE EXISTING ROWS`) use `surrealdb_query`.
---

# surrealdb_field

Manages a field (`DEFINE FIELD`). On SurrealDB 4, changing a field of a SCHEMAFULL table that already has rows is rejected unless the new definition accepts every previous value; for such migrations (`MIGRATE EXISTING ROWS`) use `surrealdb_query`.

## Example Usage

```terraform
resource "surrealdb_field" "email" {
  table  = surrealdb_table.user.name
  name   = "email"
  type   = "string"
  assert = "string::len($value) > 3" # string::is_email on 3.x+, string::is::email on 2.x
}
```

## Schema

### Required

- `name` (String) Field name or idiom, e.g. `email` or `address.city`. Changing it recreates the resource.
- `table` (String) Table the definition belongs to. Changing it recreates the resource.

### Optional

- `assert` (String) SurrealQL expression for `ASSERT`.
- `comment` (String) Comment stored with the definition.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `default` (String) SurrealQL expression for `DEFAULT`.
- `default_always` (Boolean) Render `DEFAULT ALWAYS`. Requires `default`.
- `flexible` (Boolean) Render `FLEXIBLE` (object fields may hold undeclared keys). Requires `type`.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.
- `permissions` (String) SurrealQL following `PERMISSIONS`: `NONE`, `FULL` or e.g. `FOR select WHERE published = true, FOR create, update, delete NONE`.
- `readonly` (Boolean) Render `READONLY`.
- `type` (String) SurrealQL type, e.g. `string`, `option<int>`, `record<user>`.
- `value` (String) SurrealQL expression for `VALUE`.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_field.example namespace/database/table/name
```
