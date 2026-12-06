resource "surrealdb_access" "api" {
  level = "database"
  name  = "api"
  spec  = "JWT ALGORITHM HS512 KEY '${var.jwt_key}'"
}
