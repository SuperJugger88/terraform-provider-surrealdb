resource "surrealdb_table" "user" {
  namespace   = surrealdb_namespace.app.name
  database    = surrealdb_database.main.name
  name        = "user"
  schemafull  = true
  permissions = "FOR select WHERE id = $auth.id, FOR create, update, delete NONE"
}

resource "surrealdb_table" "follows" {
  namespace     = surrealdb_namespace.app.name
  database      = surrealdb_database.main.name
  name          = "follows"
  type          = "relation"
  relation_from = ["user"]
  relation_to   = ["user"]
  enforced      = true
}
