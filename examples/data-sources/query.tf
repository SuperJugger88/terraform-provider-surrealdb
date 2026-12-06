data "surrealdb_query" "count" {
  query = "SELECT count() FROM user GROUP ALL;"
  # Without depends_on the query runs at plan time, before the table exists.
  depends_on = [surrealdb_table.user]
}

output "user_count" {
  value = jsondecode(data.surrealdb_query.count.result)[0]
}
