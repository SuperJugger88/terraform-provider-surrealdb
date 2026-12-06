//! End-to-end: applies every file in `examples/` with OpenTofu against a live SurrealDB, then checks
//! idempotency, drift repair, out-of-band deletion, import and destroy.
//!
//! Needs `tofu` on PATH and a server, so it is `#[ignore]`d: `cargo test --test e2e -- --ignored`.
//! Env: `SURREALDB_URL` (default http://localhost:8000), `SURREALDB_USERNAME` / `SURREALDB_PASSWORD` (root/root).

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

struct Server {
    url: String,
    user: String,
    pass: String,
    http: reqwest::Client,
}

impl Server {
    // reqwest is built with `rustls-no-provider`; same provider as src/client.rs.
    #[allow(deprecated)]
    fn from_env() -> Self {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let get = |k: &str, d: &str| env::var(k).unwrap_or_else(|_| d.into());
        Self {
            url: get("SURREALDB_URL", "http://localhost:8000"),
            user: get("SURREALDB_USERNAME", "root"),
            pass: get("SURREALDB_PASSWORD", "root"),
            http: reqwest::Client::new(),
        }
    }

    async fn wait_ready(&self) {
        for _ in 0..60 {
            if let Ok(r) = self.http.get(format!("{}/health", self.url)).send().await
                && r.status().is_success()
            {
                return;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        panic!("SurrealDB at {} did not become ready", self.url);
    }

    async fn sql(&self, query: &str) -> String {
        let r = self
            .http
            .post(format!("{}/sql", self.url))
            .basic_auth(&self.user, Some(&self.pass))
            .header("Accept", "application/json")
            .body(query.to_owned())
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .unwrap_or_else(|e| panic!("`{query}` failed: {e}"));
        r.text().await.unwrap()
    }
}

/// Scratch dir that is removed on drop, also when an assertion panics.
struct Work(PathBuf);

impl Work {
    fn new() -> Self {
        let dir = env::temp_dir().join(format!("surrealdb-e2e-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// Runs `tofu <args>`; returns (exit code, stdout+stderr).
    fn tofu(&self, args: &[&str]) -> (i32, String) {
        let out = Command::new("tofu")
            .arg(format!("-chdir={}", self.0.display()))
            .args(args)
            .arg("-no-color")
            .env("TF_CLI_CONFIG_FILE", self.0.join("tofurc"))
            .env("TF_IN_AUTOMATION", "1")
            .output()
            .expect("`tofu` not found on PATH");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.code().unwrap_or(-1), text)
    }

    fn ok(&self, args: &[&str]) {
        let (rc, log) = self.tofu(args);
        assert_eq!(rc, 0, "tofu {args:?} failed:\n{log}");
    }

    /// `plan` exits 0 with no changes and 2 with pending changes.
    fn expect_plan(&self, want: i32, what: &str) {
        let (rc, log) = self.tofu(&["plan", "-detailed-exitcode"]);
        assert_eq!(rc, want, "{what} (plan exit {rc}, wanted {want}):\n{log}");
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_examples(work: &Path) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    for entry in fs::read_dir(root.join("resources")).unwrap() {
        let p = entry.unwrap().path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        fs::copy(&p, work.join(format!("r_{name}"))).unwrap();
    }
    fs::copy(root.join("data-sources/query.tf"), work.join("d_query.tf")).unwrap();
}

#[tokio::test]
#[ignore = "needs `tofu` and a running SurrealDB (SURREALDB_URL)"]
async fn examples_apply_drift_import_destroy() {
    let db = Server::from_env();
    db.wait_ready().await;
    db.sql("REMOVE NAMESPACE IF EXISTS app;").await;

    let work = Work::new();
    let provider_dir = Path::new(env!("CARGO_BIN_EXE_terraform-provider-surrealdb"))
        .parent()
        .unwrap();
    fs::write(
        work.0.join("tofurc"),
        format!(
            "provider_installation {{\n  dev_overrides {{ \"SuperJugger88/surrealdb\" = \"{}\" }}\n  direct {{}}\n}}\n",
            provider_dir.display()
        ),
    )
    .unwrap();
    fs::write(
        work.0.join("setup.tf"),
        format!(
            r#"terraform {{
  required_providers {{
    surrealdb = {{ source = "SuperJugger88/surrealdb" }}
  }}
}}
variable "ci_password" {{ default = "pw-12345" }}
variable "jwt_key" {{ default = "0123456789abcdef0123456789abcdef" }}
provider "surrealdb" {{
  endpoint  = "{}"
  username  = "{}"
  password  = "{}"
  namespace = "app"
  database  = "main"
}}
"#,
            db.url, db.user, db.pass
        ),
    )
    .unwrap();
    copy_examples(&work.0);

    work.ok(&["apply", "-auto-approve"]);
    work.expect_plan(0, "second plan has no changes");

    db.sql("USE NS app DB main; DEFINE FIELD OVERWRITE email ON user TYPE option<string>;")
        .await;
    work.expect_plan(2, "out-of-band field change is detected");
    work.ok(&["apply", "-auto-approve"]);
    work.expect_plan(0, "field drift is repaired");

    db.sql("USE NS app DB main; REMOVE INDEX user_email ON user;")
        .await;
    work.expect_plan(2, "out-of-band index removal is detected");
    work.ok(&["apply", "-auto-approve"]);
    work.expect_plan(0, "index is recreated");

    work.ok(&["state", "rm", "surrealdb_index.email"]);
    work.ok(&[
        "import",
        "surrealdb_index.email",
        "app/main/user/user_email",
    ]);
    work.ok(&["apply", "-auto-approve"]);
    work.expect_plan(0, "import then apply converges");

    work.ok(&["destroy", "-auto-approve"]);
    assert!(
        !db.sql("INFO FOR ROOT;")
            .await
            .contains("DEFINE NAMESPACE app"),
        "namespace `app` still exists after destroy"
    );
}
