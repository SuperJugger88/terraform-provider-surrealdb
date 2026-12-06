mod client;
mod definition;
mod docs;
mod kinds;
mod provider;
mod query;
mod sql;

#[tokio::main]
#[allow(deprecated)] // the PQ-enabled provider needs aws-lc-rs, i.e. a C toolchain per release target
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--docs") {
        return docs::generate(std::path::Path::new(
            &args.next().unwrap_or_else(|| "docs".into()),
        ));
    }
    // tf-provider (ring) and reqwest would otherwise leave rustls without an unambiguous default.
    rustls::crypto::ring::default_provider()
        .install_default()
        .map_err(|_| anyhow::anyhow!("a rustls crypto provider is already installed"))?;
    tf_provider::serve("surrealdb", provider::SurrealProvider::default()).await
}
