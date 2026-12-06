---
page_title: "surrealdb_api"
description: |-
  Manages an API endpoint (`DEFINE API`). Requires SurrealDB 3.0 or newer.
---

# surrealdb_api

Manages an API endpoint (`DEFINE API`). Requires SurrealDB 3.0 or newer.

## Example Usage

```terraform
# SurrealDB 3.0+
resource "surrealdb_api" "hello" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  name      = "/hello"
  handlers  = "FOR get THEN { RETURN { status: 200, body: 'hello' }; }"
}
```

## Schema

### Required

- `handlers` (String) Raw clauses following the path, e.g. `FOR get THEN { RETURN { status: 200, body: 'hi' }; }`.
- `name` (String) URL path of the endpoint, e.g. `/hello`. Changing it recreates the resource.

### Optional

- `comment` (String) Comment stored with the definition.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_api.example namespace/database/name
```
