resource "surrealdb_field" "email" {
  table  = surrealdb_table.user.name
  name   = "email"
  type   = "string"
  assert = "string::is_email($value)"
}
