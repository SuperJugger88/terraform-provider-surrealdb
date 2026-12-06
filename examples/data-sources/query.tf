data "surrealdb_query" "count" {
  query = "SELECT count() FROM user GROUP ALL;"
  # Without depends_on the query runs at plan time, before the table and its records exist.
  depends_on = [surrealdb_record.admin]
}

output "user_count" {
  value = jsondecode(data.surrealdb_query.count.result)[0]
}
