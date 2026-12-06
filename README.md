# terraform-provider-surrealdb

OpenTofu/Terraform provider for SurrealDB over the HTTP `/sql` endpoint. Rust, plugin protocol 6. End-to-end tested in CI against SurrealDB 2.7, 3.3 and 4.0.

Resources: `surrealdb_namespace`, `_database`, `_table`, `_field`, `_index`, `_event`, `_analyzer`, `_function`, `_param`, `_user`, `_access`, `_sequence`, `_api`, `_bucket`, `_config` (GraphQL), `_record` (seed data), plus `surrealdb_query` (resource with `up`/`down`, and data source) for anything else. Data sources: `surrealdb_query` and `surrealdb_info` (`INFO FOR ROOT|NS|DB|TABLE`). Every resource supports `tofu import` (`ns/db/table/name`; see attribute docs), drift detection via the live `definition`, and `ns`/`db` defaults from the provider block.

| Resource | Needs |
|---|---|
| everything above except the next row | SurrealDB 2.7, 3.3, 4.0 (all end-to-end tested) |
| `_sequence`, `_api` | 3.0+ |
| `_config` | 2.x can define it, destroying it needs 3.0+ |
| `_bucket` | 4.0 (3.x only with `--allow-experimental files`; not tested) |

Not covered: `DEFINE MODULE` (needs a signed Surrealism archive, not testable here) and ML models (SurrealDB 2.7, 3.3 and 4.0 have no `DEFINE MODEL`; models are imported with `surreal ml import`). Use `surrealdb_query` for `MODULE`.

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

## Releasing

1. One-time: create the GPG key (below), add the `GPG_PRIVATE_KEY` / `GPG_PASSPHRASE` secrets, and submit the public key and the repository through the issue forms at <https://github.com/opentofu/registry#adding-providers-modules-or-gpg-keys-to-the-opentofu-registry> (namespace `SuperJugger88`, provider name `surrealdb`; forms only, not `gh`).
2. Dry run: Actions → `release` → *Run workflow*. It builds all 5 platforms, signs and verifies the checksums, and publishes nothing.
3. Release: set `version` in `Cargo.toml`, merge to the default branch, then tag it: `git tag v0.1.0 && git push origin v0.1.0` (jj: `jj bookmark create v0.1.0 -r main && jj git push --bookmark v0.1.0`). The workflow fails if the tag and `Cargo.toml` disagree.

Registry versions are immutable: a bad release is fixed by shipping the next version, so always do the dry run first.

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
mise run e2e     # tests/e2e.rs: needs tofu + docker + SurrealDB (SURREALDB_URL, root/root): examples/ apply, drift, import, destroy, and ca_cert/extra_headers through a Caddy TLS proxy
mise run cross   # linux amd64/arm64 + windows via zig
cargo build      # point a ~/.tofurc dev_overrides at target/debug
```
