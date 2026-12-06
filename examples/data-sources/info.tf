data "surrealdb_info" "db" {
  level = "database"
  # Without depends_on the read happens at plan time, before the table exists.
  depends_on = [surrealdb_table.user]
}

output "tables" {
  value = keys(jsondecode(data.surrealdb_info.db.result).tables)
}
