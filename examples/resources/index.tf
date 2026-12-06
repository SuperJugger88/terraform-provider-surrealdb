resource "surrealdb_index" "email" {
  table  = surrealdb_table.user.name
  name   = "user_email"
  fields = [surrealdb_field.email.name]
  unique = true
}
