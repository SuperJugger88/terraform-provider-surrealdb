resource "surrealdb_function" "greet" {
  name    = "greet"
  args    = ["$name: string"]
  returns = "string"
  body    = "RETURN \"Hello, \" + $name;"
}
