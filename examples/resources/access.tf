resource "surrealdb_access" "api" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  level     = "database"
  name      = "api"
  spec      = "JWT ALGORITHM HS512 KEY '${var.jwt_key}'"
}
