---
page_title: "surrealdb_function"
description: |-
  Manages a custom function (`DEFINE FUNCTION`).
---

# surrealdb_function

Manages a custom function (`DEFINE FUNCTION`).

## Example Usage

```terraform
resource "surrealdb_function" "greet" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  name      = "greet"
  args      = ["$name: string"]
  returns   = "string"
  body      = "RETURN \"Hello, \" + $name;"
}
```

## Schema

### Required

- `body` (String) Function body (the contents of `{ ... }`).
- `name` (String) Function name with or without the `fn::` prefix, e.g. `util::slug`. Changing it recreates the resource.

### Optional

- `args` (List of String) Parameters, e.g. `$name: string`.
- `comment` (String) Comment stored with the definition.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.
- `permissions` (String) SurrealQL following `PERMISSIONS`: `NONE`, `FULL` or e.g. `FOR select WHERE published = true, FOR create, update, delete NONE`.
- `returns` (String) Return type.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_function.example namespace/database/name
```
