//! Which crate may depend on what. A new crate needs an entry here before it builds green.
//! Library crates stay single-purpose (one job each, like Rat Stack cartridges); apps wire them.

use std::path::Path;

use serde_json::Value;

use crate::{Result, run};

/// Normal (non-dev) dependencies each library crate may have. Anything else fails.
const RULES: &[(&str, &[&str])] = &[
    // The domain: pure Rust, std only.
    ("folio-core", &[]),
    // Reads EPUB containers. No UI, no Rune.
    ("folio-epub", &["roxmltree", "zip"]),
    // XHTML + CSS to the document model. No container access, no Rune.
    ("folio-doc", &["roxmltree"]),
    // Pagination. Pure: line measuring comes in through a trait; rune-justify is a pure solver.
    ("folio-layout", &["folio-core", "folio-doc", "rune-justify"]),
    // The book store: identity, private copies, positions. Std only, plus folio's parsers.
    ("folio-library", &["folio-doc", "folio-epub"]),
    // Views. No file or platform access, so no epub parsing here either.
    (
        "folio-ui",
        &["folio-core", "folio-doc", "folio-layout", "rune"],
    ),
];

/// Crates that may depend on anything: deployable apps and tooling.
const UNRESTRICTED: &[&str] = &["folio", "folio-cli", "xtask"];

pub fn check(root: &Path) -> Result {
    let out = run::cargo_output(
        root,
        &["metadata", "--format-version", "1", "--no-deps"],
        &[],
    )?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let meta: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let packages = meta["packages"].as_array().cloned().unwrap_or_default();
    let mut problems = Vec::new();
    for pkg in &packages {
        let name = pkg["name"].as_str().unwrap_or_default();
        if UNRESTRICTED.contains(&name) {
            continue;
        }
        let Some((_, allowed)) = RULES.iter().find(|(n, _)| *n == name) else {
            problems.push(format!(
                "{name}: no boundary rule. Add it to xtask/src/boundaries.rs."
            ));
            continue;
        };
        for dep in pkg["dependencies"].as_array().into_iter().flatten() {
            let dep_name = dep["name"].as_str().unwrap_or_default();
            let is_dev = dep["kind"].as_str() == Some("dev");
            if !is_dev && !allowed.contains(&dep_name) {
                problems.push(format!(
                    "{name} may not depend on {dep_name} (allowed: {allowed:?})"
                ));
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}
