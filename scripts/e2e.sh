#!/usr/bin/env bash
# End-to-end check against a live SurrealDB: applies every file in examples/ with OpenTofu, then
# checks idempotency, drift repair, out-of-band deletion, import and destroy.
#   SURREALDB_URL (default http://localhost:8000), SURREALDB_USERNAME/PASSWORD (default root/root)
set -euo pipefail
cd "$(dirname "$0")/.."

url=${SURREALDB_URL:-http://localhost:8000}
user=${SURREALDB_USERNAME:-root}
pass=${SURREALDB_PASSWORD:-root}

sql() {
  curl -sf -u "$user:$pass" -H 'Accept: application/json' -H 'Content-Type: text/plain' -d "$1" "$url/sql"
}
tf() { tofu -chdir="$work" "$@" -no-color; }
# plan must exit with $1 (0 = no changes, 2 = changes pending)
expect_plan() {
  set +e
  tf plan -detailed-exitcode >"$work/plan.log" 2>&1
  local rc=$?
  set -e
  if [ "$rc" -ne "$1" ]; then
    echo "FAIL: $2 (plan exit $rc, wanted $1)"; cat "$work/plan.log"; exit 1
  fi
  echo "ok: $2"
}

cargo build --quiet
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cat >"$work/tofurc" <<EOF
provider_installation {
  dev_overrides { "SuperJugger88/surrealdb" = "$PWD/target/debug" }
  direct {}
}
EOF
export TF_CLI_CONFIG_FILE="$work/tofurc" TF_IN_AUTOMATION=1

cat >"$work/setup.tf" <<EOF
terraform {
  required_providers {
    surrealdb = { source = "SuperJugger88/surrealdb" }
  }
}
variable "ci_password" { default = "pw-12345" }
variable "jwt_key" { default = "0123456789abcdef0123456789abcdef" }
provider "surrealdb" {
  endpoint  = "$url"
  username  = "$user"
  password  = "$pass"
  namespace = "app"
  database  = "main"
}
EOF
for f in examples/resources/*.tf; do cp "$f" "$work/r_$(basename "$f")"; done
cp examples/data-sources/query.tf "$work/d_query.tf"

sql 'REMOVE NAMESPACE IF EXISTS app;' >/dev/null

tf apply -auto-approve >"$work/apply.log" 2>&1 || { cat "$work/apply.log"; exit 1; }
echo "ok: apply"
expect_plan 0 "second plan has no changes"

sql 'USE NS app DB main; DEFINE FIELD OVERWRITE email ON user TYPE option<string>;' >/dev/null
expect_plan 2 "out-of-band field change is detected"
tf apply -auto-approve >"$work/apply.log" 2>&1 || { cat "$work/apply.log"; exit 1; }
expect_plan 0 "drift is repaired"

sql 'USE NS app DB main; REMOVE INDEX user_email ON user;' >/dev/null
expect_plan 2 "out-of-band index removal is detected"
tf apply -auto-approve >"$work/apply.log" 2>&1 || { cat "$work/apply.log"; exit 1; }
expect_plan 0 "index is recreated"

tf state rm surrealdb_index.email >/dev/null
tf import surrealdb_index.email app/main/user/user_email >"$work/import.log" 2>&1 || { cat "$work/import.log"; exit 1; }
tf apply -auto-approve >"$work/apply.log" 2>&1 || { cat "$work/apply.log"; exit 1; }
expect_plan 0 "import then apply converges"

tf destroy -auto-approve >"$work/destroy.log" 2>&1 || { cat "$work/destroy.log"; exit 1; }
if sql 'INFO FOR ROOT;' | grep -q 'DEFINE NAMESPACE app'; then
  echo "FAIL: namespace app still exists after destroy"; exit 1
fi
echo "ok: destroy removed everything"
