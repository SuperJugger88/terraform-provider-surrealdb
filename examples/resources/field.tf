resource "surrealdb_field" "email" {
  table  = surrealdb_table.user.name
  name   = "email"
  type   = "string"
  assert = "string::len($value) > 3" # string::is_email on 3.x+, string::is::email on 2.x
}
