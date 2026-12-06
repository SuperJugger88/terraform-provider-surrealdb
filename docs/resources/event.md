---
page_title: "surrealdb_event"
description: |-
  Manages an event (`DEFINE EVENT`).
---

# surrealdb_event

Manages an event (`DEFINE EVENT`).

## Example Usage

```terraform
resource "surrealdb_event" "audit" {
  table = surrealdb_table.user.name
  name  = "audit"
  when  = "$event = \"UPDATE\""
  then  = "{ CREATE audit_log SET user = $value.id, at = time::now(); }"
}
```

## Schema

### Required

- `name` (String) Name of the definition. Changing it recreates the resource.
- `table` (String) Table the definition belongs to. Changing it recreates the resource.
- `then` (String) SurrealQL action (rendered after `THEN`), e.g. `{ CREATE log SET ... }`.
- `when` (String) SurrealQL condition (rendered after `WHEN`).

### Optional

- `comment` (String) Comment stored with the definition.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_event.example namespace/database/table/name
```
