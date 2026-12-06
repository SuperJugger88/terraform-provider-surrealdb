resource "surrealdb_query" "seed" {
  up       = "CREATE settings:default SET theme = 'dark';"
  down     = "DELETE settings:default;"
  triggers = { version = "1" }
}
