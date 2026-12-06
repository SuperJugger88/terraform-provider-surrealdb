---
page_title: "surrealdb_analyzer"
description: |-
  Manages a full-text analyzer (`DEFINE ANALYZER`).
---

# surrealdb_analyzer

Manages a full-text analyzer (`DEFINE ANALYZER`).

## Example Usage

```terraform
resource "surrealdb_analyzer" "english" {
  namespace  = surrealdb_namespace.app.name
  database   = surrealdb_database.main.name
  name       = "english"
  tokenizers = ["blank", "class"]
  filters    = ["lowercase", "snowball(english)"]
}
```

## Schema

### Required

- `name` (String) Name of the definition. Changing it recreates the resource.

### Optional

- `comment` (String) Comment stored with the definition.
- `database` (String) Database. Defaults to the provider `database`. Changing it recreates the resource.
- `filters` (List of String) Filters, e.g. `lowercase`, `ascii`, `snowball(english)`, `ngram(1,3)`.
- `function` (String) Custom `fn::` function used to pre-process text.
- `namespace` (String) Namespace. Defaults to the provider `namespace`. Changing it recreates the resource.
- `tokenizers` (List of String) Tokenizers, e.g. `blank`, `class`, `camel`, `punct`.

### Read-Only

- `definition` (String) Definition as reported by `INFO FOR ...`. When it changes outside of OpenTofu the resource is re-applied.
- `id` (String) Identifier, usable with `tofu import`.

## Import

```sh
tofu import surrealdb_analyzer.example namespace/database/name
```
