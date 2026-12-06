//! `terraform-provider-surrealdb --docs <dir>`: renders the registry docs
//! (`index.md`, `resources/*.md`, `data-sources/*.md`) from the live schemas
//! and the HCL under `examples/`. Hand-written pages live in `docs/guides/`.

use std::{fmt::Write, fs, path::Path};

use anyhow::{Context, Result, anyhow};
use tf_provider::{
    Diagnostics, Provider,
    schema::{Attribute, AttributeConstraint, AttributeType, Schema},
};

use crate::{kinds, provider::SurrealProvider};

const PROVIDER_EXAMPLE: &str = include_str!("../examples/provider/provider.tf");

macro_rules! example {
    ($name:literal) => {
        include_str!(concat!("../examples/resources/", $name, ".tf"))
    };
}

fn resource_example(name: &str) -> &'static str {
    match name {
        "namespace" => example!("namespace"),
        "database" => example!("database"),
        "table" => example!("table"),
        "field" => example!("field"),
        "index" => example!("index"),
        "event" => example!("event"),
        "analyzer" => example!("analyzer"),
        "function" => example!("function"),
        "param" => example!("param"),
        "user" => example!("user"),
        "access" => example!("access"),
        "query" => example!("query"),
        "sequence" => example!("sequence"),
        "api" => example!("api"),
        "bucket" => example!("bucket"),
        "config" => example!("config"),
        "record" => example!("record"),
        _ => "",
    }
}

fn ty(t: &AttributeType) -> String {
    match t {
        AttributeType::String => "String".into(),
        AttributeType::Number => "Number".into(),
        AttributeType::Bool => "Boolean".into(),
        AttributeType::List(i) => format!("List of {}", ty(i)),
        AttributeType::Set(i) => format!("Set of {}", ty(i)),
        AttributeType::Map(i) => format!("Map of {}", ty(i)),
        _ => "Dynamic".into(),
    }
}

fn section(out: &mut String, title: &str, attrs: &[(&String, &Attribute)]) {
    if attrs.is_empty() {
        return;
    }
    let _ = writeln!(out, "### {title}\n");
    for (name, a) in attrs {
        let sensitive = if a.sensitive { ", Sensitive" } else { "" };
        let _ = writeln!(
            out,
            "- `{name}` ({}{sensitive}) {}",
            ty(&a.attr_type),
            a.description.content
        );
    }
    out.push('\n');
}

fn page(heading: &str, description: &str, schema: &Schema, example: &str) -> String {
    let mut attrs: Vec<_> = schema.block.attributes.iter().collect();
    attrs.sort_by_key(|(k, _)| *k);
    let pick = |want: &[AttributeConstraint]| -> Vec<(&String, &Attribute)> {
        attrs
            .iter()
            .copied()
            .filter(|(_, a)| want.contains(&a.constraint))
            .collect()
    };
    let mut out = format!(
        "---\npage_title: \"{heading}\"\ndescription: |-\n  {description}\n---\n\n# {heading}\n\n{description}\n\n"
    );
    if !example.is_empty() {
        let _ = write!(
            out,
            "## Example Usage\n\n```terraform\n{}\n```\n\n",
            example.trim_end()
        );
    }
    out.push_str("## Schema\n\n");
    section(
        &mut out,
        "Required",
        &pick(&[AttributeConstraint::Required]),
    );
    section(
        &mut out,
        "Optional",
        &pick(&[
            AttributeConstraint::Optional,
            AttributeConstraint::OptionalComputed,
        ]),
    );
    section(
        &mut out,
        "Read-Only",
        &pick(&[AttributeConstraint::Computed]),
    );
    out
}

fn import_section(kind: kinds::Kind) -> String {
    format!(
        "## Import\n\n```sh\ntofu import surrealdb_{0}.example {1}\n```\n",
        kind.type_name(),
        kind.id_format()
    )
}

fn write(dir: &Path, rel: &str, body: String) -> Result<()> {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().expect("rel has a parent"))?;
    fs::write(&path, body).with_context(|| format!("writing {}", path.display()))
}

pub fn generate(dir: &Path) -> Result<()> {
    let provider = SurrealProvider::default();
    let mut diags = Diagnostics::default();
    let schema = provider
        .schema(&mut diags)
        .ok_or_else(|| anyhow!("provider has no schema"))?;
    let mut index = page(
        "SurrealDB Provider",
        &schema.block.description.content,
        &schema,
        PROVIDER_EXAMPLE,
    );
    index.push_str(
        "## Notes\n\n\
         - Resources that rely on the provider `namespace`/`database` defaults have no dependency on the \
         `surrealdb_namespace`/`surrealdb_database` resources (SurrealDB creates both implicitly on first use). \
         Reference them explicitly (`namespace = surrealdb_namespace.app.name`) or use `depends_on`.\n\
         - See the guides for [GCP and AWS](guides/gcp-aws.md) connectivity.\n",
    );
    write(dir, "index.md", index)?;

    let resources = provider
        .get_resources(&mut diags)
        .ok_or_else(|| anyhow!("no resources"))?;
    for (name, r) in &resources {
        let s = r
            .schema(&mut diags)
            .ok_or_else(|| anyhow!("no schema for {name}"))?;
        let mut body = page(
            &format!("surrealdb_{name}"),
            &s.block.description.content,
            &s,
            resource_example(name),
        );
        if let Some(kind) = kinds::ALL.into_iter().find(|k| k.type_name() == name) {
            body.push_str(&import_section(kind));
        }
        write(dir, &format!("resources/{name}.md"), body)?;
    }
    let sources = provider
        .get_data_sources(&mut diags)
        .ok_or_else(|| anyhow!("no data sources"))?;
    for (name, d) in &sources {
        let s = d
            .schema(&mut diags)
            .ok_or_else(|| anyhow!("no schema for {name}"))?;
        let body = page(
            &format!("surrealdb_{name} (Data Source)"),
            &s.block.description.content,
            &s,
            match name.as_str() {
                "info" => include_str!("../examples/data-sources/info.tf"),
                _ => include_str!("../examples/data-sources/query.tf"),
            },
        );
        write(dir, &format!("data-sources/{name}.md"), body)?;
    }
    if let Some(e) = diags.errors.first() {
        return Err(anyhow!("schema error: {}", e.summary));
    }
    Ok(())
}
