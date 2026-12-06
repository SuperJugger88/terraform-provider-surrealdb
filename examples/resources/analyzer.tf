resource "surrealdb_analyzer" "english" {
  namespace  = surrealdb_namespace.app.name
  database   = surrealdb_database.main.name
  name       = "english"
  tokenizers = ["blank", "class"]
  filters    = ["lowercase", "snowball(english)"]
}
