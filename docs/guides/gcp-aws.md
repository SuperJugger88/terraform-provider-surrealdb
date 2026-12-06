---
page_title: "Running against GCP and AWS"
description: |-
  TLS, auth headers and retries for SurrealDB behind Cloud Run, IAP, ALB or a private CA.
---

# GCP

## Cloud Run with IAM

SurrealDB owns the `Authorization` header, so send the Google ID token in `X-Serverless-Authorization` (Cloud Run reads it and strips it before forwarding).

```terraform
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

## IAP and internal CAs

Behind Identity-Aware Proxy send the OIDC token as `Proxy-Authorization`. For a GKE internal load balancer or CA Service certificate, set `ca_cert` to the PEM bundle.

# AWS

```terraform
provider "surrealdb" {
  endpoint = "https://${aws_lb.surreal.dns_name}"
  username = "root"
  password = data.aws_secretsmanager_secret_version.root.secret_string
  ca_cert  = data.aws_acmpca_certificate_authority.this.certificate
  retries  = 6
}
```

- `ca_cert` trusts a private CA (AWS Private CA) in addition to the system roots.
- `retries` covers HTTP 502/503/504 while targets register behind an ALB/NLB, and connection errors.
- SigV4-signed endpoints (API Gateway or Lambda URLs with `AWS_IAM`) are not supported.
