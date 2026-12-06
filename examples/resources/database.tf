resource "surrealdb_database" "main" {
  namespace  = surrealdb_namespace.app.name
  name       = "main"
  changefeed = "7d"
}
