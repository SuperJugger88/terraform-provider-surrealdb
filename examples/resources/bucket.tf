# SurrealDB 4.0 (3.x needs `--allow-experimental files`)
resource "surrealdb_bucket" "uploads" {
  namespace   = surrealdb_namespace.app.name
  database    = surrealdb_database.main.name
  name        = "uploads"
  backend     = "memory"
  permissions = "FULL"
}
