resource "surrealdb_function" "greet" {
  namespace = surrealdb_namespace.app.name
  database  = surrealdb_database.main.name
  name      = "greet"
  args      = ["$name: string"]
  returns   = "string"
  body      = "RETURN \"Hello, \" + $name;"
}
