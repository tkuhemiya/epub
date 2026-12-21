use std::path::Path;
use std::process::{Command, Output};

use crate::Result;

/// Runs cargo with inherited output; a non-zero exit is an error.
pub fn cargo(root: &Path, args: &[&str]) -> Result {
    let status = Command::new("cargo")
        .args(args)
        .current_dir(root)
        .status()
        .map_err(|e| format!("cargo {}: {e}", args.join(" ")))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("cargo {} failed", args.join(" ")))
    }
}

/// Runs cargo and captures its output, whatever the exit code.
pub fn cargo_output(dir: &Path, args: &[&str], envs: &[(&str, &Path)]) -> Result<Output> {
    let mut cmd = Command::new("cargo");
    cmd.args(args).current_dir(dir);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    cmd.output()
        .map_err(|e| format!("cargo {}: {e}", args.join(" ")))
}
