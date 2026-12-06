# SurrealDB 3.0+
resource "surrealdb_sequence" "invoice" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  name      = "invoice_no"
  batch     = 100
  start     = 1000
  timeout   = "3s"
}
