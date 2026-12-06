---
page_title: "surrealdb_sequence"
description: |-
  Manages a sequence (`DEFINE SEQUENCE`). Requires SurrealDB 3.0 or newer.
---

# surrealdb_sequence

Manages a sequence (`DEFINE SEQUENCE`). Requires SurrealDB 3.0 or newer.

## Example Usage

```terraform
# SurrealDB 3.0+
resource "surrealdb_sequence" "invoice" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  name      = "invoice_no"
  batch     = 100
  start     = 1000
  timeout   = "3s"
}
```

## Schema

### Required

- `name` (String) Name of the definition. Changing it recreates the resource.

### Optional

- `batch` (Number) Number of values reserved per node at once.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.
- `start` (Number) First value of the sequence.
- `timeout` (String) Duration after which a `nextval` call gives up, e.g. `3s`.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_sequence.example namespace/database/name
```
