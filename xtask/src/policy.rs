//! The agent hook that blocks fence bypasses must keep blocking them.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::Result;

const CASES: &[(&str, bool)] = &[
    (r#"{"command":"git commit --no-verify -m x"}"#, false),
    (r#"{"command":"git commit -n -m x"}"#, false),
    (r#"{"command":"git push --no-verify"}"#, false),
    (
        r#"{"command":"git config core.hooksPath /dev/null"}"#,
        false,
    ),
    (r#"{"command":"git commit -m \"add -n flag docs\""}"#, true),
    (r#"{"command":"git config core.hooksPath .githooks"}"#, true),
    (r#"{"command":"cargo xtask ci"}"#, true),
    (r#"{"command":"git commit -m x"}"#, true),
];

pub fn check(root: &Path) -> Result {
    let script = root.join("scripts/vcs-command-policy.sh");
    let mut problems = Vec::new();
    for (input, allowed) in CASES {
        let mut child = Command::new("sh")
            .arg(&script)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(input.as_bytes())
                .map_err(|e| e.to_string())?;
        }
        let ok = child.wait().map_err(|e| e.to_string())?.success();
        if ok != *allowed {
            let want = if *allowed { "allowed" } else { "blocked" };
            problems.push(format!("policy: {input} should be {want}"));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}
