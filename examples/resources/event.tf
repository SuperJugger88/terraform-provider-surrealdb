resource "surrealdb_event" "audit" {
  table = surrealdb_table.user.name
  name  = "audit"
  when  = "$event = \"UPDATE\""
  then  = "{ CREATE audit_log SET user = $value.id, at = time::now(); }"
}
