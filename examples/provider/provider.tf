provider "surrealdb" {
  endpoint  = "https://surreal.example.com"
  username  = "root"
  password  = var.surreal_root_password
  namespace = "app"
  database  = "main"
}
