---
page_title: "surrealdb_param"
description: |-
  Manages a global parameter (`DEFINE PARAM`).
---

# surrealdb_param

Manages a global parameter (`DEFINE PARAM`).

## Example Usage

```terraform
resource "surrealdb_param" "page_size" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  name      = "page_size"
  value     = "50"
}
```

## Schema

### Required

- `name` (String) Parameter name with or without the leading `$`. Changing it recreates the resource.
- `value` (String) SurrealQL expression for `VALUE`.

### Optional

- `comment` (String) Comment stored with the definition.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.
- `permissions` (String) SurrealQL following `PERMISSIONS`: `NONE`, `FULL` or e.g. `FOR select WHERE published = true, FOR create, update, delete NONE`.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_param.example namespace/database/name
```
