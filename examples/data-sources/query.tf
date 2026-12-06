data "surrealdb_query" "count" {
  query = "SELECT count() FROM user GROUP ALL;"
}

output "user_count" {
  value = jsondecode(data.surrealdb_query.count.result)[0][0].count
}
