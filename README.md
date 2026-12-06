# terraform-provider-surrealdb

OpenTofu/Terraform provider for SurrealDB 2.x/3.x over the HTTP `/sql` endpoint. Rust, plugin protocol 6.

Resources: `surrealdb_namespace`, `_database`, `_table`, `_field`, `_index`, `_event`, `_analyzer`, `_function`, `_param`, `_user`, `_access`, plus `surrealdb_query` (resource with `up`/`down`, and data source) for anything else. Every resource supports `tofu import` (`ns/db/table/name`; see attribute docs), drift detection via the live `definition`, and `ns`/`db` defaults from the provider block.

Attributes that hold raw SurrealQL (`permissions`, `value`, `assert`, `spec`, `options`, ...) are passed through verbatim; names and string values are escaped.

## Connection

All settings accept a `SURREALDB_*` env var (`URL`, `USERNAME`, `PASSWORD`, `TOKEN`, `NAMESPACE`, `DATABASE`, `AUTH_LEVEL`, `CA_CERT`, `INSECURE_SKIP_VERIFY`).

### GCP (Cloud Run / GKE / IAP)

Cloud Run with IAM auth: SurrealDB owns `Authorization`, so send the Google ID token in `X-Serverless-Authorization`.

```hcl
data "google_service_account_id_token" "run" {
  target_audience = google_cloud_run_v2_service.surreal.uri
}

provider "surrealdb" {
  endpoint = google_cloud_run_v2_service.surreal.uri
  username = "root"
  password = data.google_secret_manager_secret_version.root.secret_data
  extra_headers = {
    "X-Serverless-Authorization" = "Bearer ${data.google_service_account_id_token.run.id_token}"
  }
}
```

Behind IAP use `Proxy-Authorization`. Internal CA (GKE internal LB, CAS): set `ca_cert`.

### AWS (ALB / EC2 / ECS / EKS)

```hcl
provider "surrealdb" {
  endpoint = "https://${aws_lb.surreal.dns_name}"
  username = "root"
  password = data.aws_secretsmanager_secret_version.root.secret_string
  ca_cert  = data.aws_acmpca_certificate_authority.this.certificate # AWS Private CA
  retries  = 6 # targets still registering behind the ALB return 502/503/504
}
```

Not supported: SigV4-signed endpoints (API Gateway / Lambda URL with `AWS_IAM`); put SurrealDB behind an ALB/NLB or use a header-based gateway.

## Install

```hcl
terraform {
  required_providers { surrealdb = { source = "SuperJugger88/surrealdb" } }
}
```

Release: push a `vX.Y.Z` tag; `.github/workflows/release.yml` builds 5 platforms, signs `SHA256SUMS` with GPG and attaches the registry layout. Then submit the repo (`terraform-provider-surrealdb`) and the GPG public key at the OpenTofu registry.

## Docs

`docs/` is generated: `mise run docs` (`terraform-provider-surrealdb --docs docs`) renders the provider/resource pages from the schema and `examples/`. `docs/guides/` is hand-written. CI fails when `docs/` is stale.

## GPG key for releases

```sh
gpg --full-generate-key                      # RSA 4096, no expiry, your GitHub e-mail
gpg --list-secret-keys --keyid-format long   # note the key id after rsa4096/
gpg --armor --export-secret-keys <KEYID> > private.asc   # -> GitHub secret GPG_PRIVATE_KEY
gpg --armor --export <KEYID>             > public.asc    # -> OpenTofu registry signing key
```

Add `GPG_PRIVATE_KEY` (contents of `private.asc`) and `GPG_PASSPHRASE` as repository secrets, then delete `private.asc`.

## Develop

```sh
mise run check   # fmt + clippy + tests (TLS/ca_cert, extra_headers, retries run against a local fake server)
mise run ci      # + deny, docs check, gitleaks, actionlint
mise run cross   # linux amd64/arm64 + windows via zig
cargo build      # point a ~/.tofurc dev_overrides at target/debug
```
