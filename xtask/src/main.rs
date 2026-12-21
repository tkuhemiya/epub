//! The fence. Rules that matter live here as checks, not as prose.
//!
//! - `cargo xtask ci`: fmt, clippy (warnings fail), tests, then the fence. The pre-commit hook runs this.
//! - `cargo xtask fence`: crate boundaries, file size, debt ledger, the agent hook, and the canary.
//! - `cargo xtask debt`: rewrite debt.md from the #[expect] attributes in the tree.
//! - `cargo xtask canary`: prove the lint config still catches planted bugs.

mod boundaries;
mod canary;
mod debt;
mod files;
mod policy;
mod run;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

type Result<T = ()> = std::result::Result<T, String>;

fn main() -> ExitCode {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    let root = workspace_root();
    let result = match cmd.as_str() {
        "ci" => ci(&root),
        "fence" => fence(&root),
        "debt" => debt::write(&root),
        "canary" => canary::run(&root),
        _ => Err("usage: cargo xtask <ci|fence|debt|canary>".to_owned()),
    };
    let mut err = std::io::stderr().lock();
    match result {
        Ok(()) => {
            let _ignored = writeln!(err, "xtask {cmd}: ok");
            ExitCode::SUCCESS
        }
        Err(message) => {
            let _ignored = writeln!(err, "xtask {cmd}: FAILED\n{message}");
            ExitCode::FAILURE
        }
    }
}

fn ci(root: &Path) -> Result {
    run::cargo(root, &["fmt", "--all", "--check"])?;
    run::cargo(
        root,
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    run::cargo(root, &["test", "--workspace"])?;
    kotlin_tests(root)?;
    fence(root)
}

fn kotlin_tests(root: &Path) -> Result {
    let script = root.join("scripts/test-kotlin.sh");
    let status = Command::new("bash")
        .arg(script)
        .current_dir(root)
        .status()
        .map_err(|e| format!("scripts/test-kotlin.sh: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("scripts/test-kotlin.sh failed".into())
    }
}

fn fence(root: &Path) -> Result {
    boundaries::check(root)?;
    files::check(root)?;
    debt::check(root)?;
    policy::check(root)?;
    canary::run(root)
}

fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().map_or(manifest.clone(), PathBuf::from)
}
