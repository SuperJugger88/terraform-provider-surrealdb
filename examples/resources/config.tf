# One per database. Destroying it needs SurrealDB 3.0+.
resource "surrealdb_config" "graphql" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  tables    = "AUTO"
  functions = "AUTO"
}
