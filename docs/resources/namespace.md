---
page_title: "surrealdb_namespace"
description: |-
  Manages a SurrealDB namespace (`DEFINE NAMESPACE`). Requires root credentials.
---

# surrealdb_namespace

Manages a SurrealDB namespace (`DEFINE NAMESPACE`). Requires root credentials.

## Example Usage

```terraform
resource "surrealdb_namespace" "app" {
  name    = "app"
  comment = "Application namespace"
}
```

## Schema

### Required

- `name` (String) Name of the definition. Changing it recreates the resource.

### Optional

- `comment` (String) Comment stored with the definition.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_namespace.example name
```
