resource "surrealdb_record" "admin" {
  table   = surrealdb_table.user.name
  key     = "admin"
  content = "{ email: 'admin@example.com' }"
  # The table is schemafull: the record needs the field to exist first.
  depends_on = [surrealdb_field.email]
}
