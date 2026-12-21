//! Proves the lint config still catches. Deleting one line from [workspace.lints] would silence
//! a rule and every build would stay green, so this plants bugs in a scratch crate that copies the
//! workspace lints and checks clippy names each one. A clean control crate must pass.

use std::fs;
use std::path::Path;

use crate::{Result, run};

/// Each planted bug and the lint that must catch it.
const PLANTS: &[(&str, &str)] = &[
    (
        "clippy::unwrap_used",
        "pub fn a(x: Option<u8>) -> u8 { x.unwrap() }",
    ),
    (
        "clippy::expect_used",
        "pub fn b(x: Option<u8>) -> u8 { x.expect(\"x\") }",
    ),
    ("clippy::dbg_macro", "pub fn c(x: u8) -> u8 { dbg!(x) }"),
    ("clippy::print_stdout", "pub fn d() { println!(\"hi\"); }"),
    (
        "clippy::allow_attributes",
        "#[allow(dead_code, reason = \"r\")] fn e() {}",
    ),
    (
        "clippy::allow_attributes_without_reason",
        "#[expect(dead_code)] fn f() {}",
    ),
    ("clippy::todo", "pub fn g() { todo!() }"),
    ("clippy::panic", "pub fn h() { panic!(\"no\") }"),
    (
        "unsafe_code",
        "pub fn i() -> u8 { unsafe { core::mem::zeroed() } }",
    ),
];

const CLEAN: &str = "pub fn ok(x: Option<u8>) -> u8 { x.unwrap_or_default() }\n";

pub fn run(root: &Path) -> Result {
    let lints = workspace_lints(root)?;
    let base = root.join("target/fence-canary");
    let target = root.join("target/fence-canary-target");

    let planted = PLANTS.iter().fold(String::new(), |mut acc, (_, code)| {
        acc.push_str(code);
        acc.push('\n');
        acc
    });
    let out = clippy(&base.join("planted"), &lints, &planted, &target)?;
    let missing: Vec<&str> = PLANTS
        .iter()
        .map(|(lint, _)| *lint)
        .filter(|lint| !mentions(&out, lint))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "canary: these planted bugs were NOT caught: {missing:?}\n{out}"
        ));
    }

    let clean = clippy(&base.join("clean"), &lints, CLEAN, &target)?;
    if clean.contains("error") || clean.contains("warning:") {
        return Err(format!(
            "canary: the clean control failed, so the canary can't be trusted:\n{clean}"
        ));
    }
    Ok(())
}

/// True when the output names this lint as a whole word, in snake or kebab case.
fn mentions(out: &str, lint: &str) -> bool {
    let short = lint.trim_start_matches("clippy::");
    [short.to_owned(), short.replace('_', "-")]
        .iter()
        .any(|name| {
            out.match_indices(name.as_str()).any(|(i, m)| {
                let next = out[i + m.len()..].chars().next();
                !next.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            })
        })
}

fn clippy(dir: &Path, lints: &str, src: &str, target: &Path) -> Result<String> {
    fs::create_dir_all(dir.join("src")).map_err(|e| e.to_string())?;
    let manifest = format!(
        "[package]\nname = \"canary\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n[workspace]\n\n{lints}"
    );
    fs::write(dir.join("Cargo.toml"), manifest).map_err(|e| e.to_string())?;
    fs::write(dir.join("src/lib.rs"), src).map_err(|e| e.to_string())?;
    let out = run::cargo_output(
        dir,
        &["clippy", "--quiet", "--", "-D", "warnings"],
        &[("CARGO_TARGET_DIR", target)],
    )?;
    Ok(String::from_utf8_lossy(&out.stderr).into_owned())
}

/// The [workspace.lints.*] tables from the root manifest, renamed to [lints.*].
fn workspace_lints(root: &Path) -> Result<String> {
    let text = fs::read_to_string(root.join("Cargo.toml")).map_err(|e| e.to_string())?;
    let mut out = String::new();
    let mut inside = false;
    for line in text.lines() {
        if line.starts_with('[') {
            inside = line.starts_with("[workspace.lints.");
        }
        if inside {
            out.push_str(&line.replacen("[workspace.lints.", "[lints.", 1));
            out.push('\n');
        }
    }
    if out.contains("[lints.clippy]") {
        Ok(out)
    } else {
        Err("no [workspace.lints.clippy] in Cargo.toml".to_owned())
    }
}
