resource "surrealdb_query" "seed" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  up        = "CREATE settings:default SET theme = 'dark';"
  down      = "DELETE settings:default;"
  triggers  = { version = "1" }
}
