resource "surrealdb_table" "user" {
  name        = "user"
  schemafull  = true
  permissions = "FOR select WHERE id = $auth.id, FOR create, update, delete NONE"
}

resource "surrealdb_table" "follows" {
  name          = "follows"
  type          = "relation"
  relation_from = ["user"]
  relation_to   = ["user"]
  enforced      = true
}
