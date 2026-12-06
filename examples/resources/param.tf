resource "surrealdb_param" "page_size" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  name      = "page_size"
  value     = "50"
}
