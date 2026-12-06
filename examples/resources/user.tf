resource "surrealdb_user" "ci" {
  level     = "database"
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  name      = "ci"
  password  = var.ci_password
  roles     = ["EDITOR"]
}
