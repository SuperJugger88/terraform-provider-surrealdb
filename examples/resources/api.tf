# SurrealDB 3.0+
resource "surrealdb_api" "hello" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  name      = "/hello"
  handlers  = "FOR get THEN { RETURN { status: 200, body: 'hello' }; }"
}
