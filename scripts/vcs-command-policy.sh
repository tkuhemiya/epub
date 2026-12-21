#!/bin/sh
# Claude Code PreToolUse hook: refuses shell commands that skip or disable the fence.
# Reads the tool call as JSON on stdin. Exit 2 blocks the call and shows the reason to the agent.
input=$(cat)
block() {
  echo "Blocked by scripts/vcs-command-policy.sh: $1. The fence (cargo xtask ci) must pass; fix the failure instead." >&2
  exit 2
}
case "$input" in
  *--no-verify*) block "--no-verify skips the pre-commit fence" ;;
  *"core.hooksPath .githooks"*) ;;
  *core.hooksPath*) block "changing core.hooksPath disables the pre-commit fence" ;;
esac
if printf '%s' "$input" | grep -Eq 'git[^"]*commit[^"]*[[:space:]]-n([[:space:]]|\\"|"|$)'; then
  block "git commit -n skips the pre-commit fence"
fi
exit 0
