resource "surrealdb_analyzer" "english" {
  name       = "english"
  tokenizers = ["blank", "class"]
  filters    = ["lowercase", "snowball(english)"]
}
