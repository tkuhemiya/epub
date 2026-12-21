#!/usr/bin/env bash
# Smoke-test the shipped `folio` binary's Rune --script host only.
#
# Page-turn logic, library restore, menu, and theme are covered by
# `cargo test -p folio reader_paging` (`apps/folio/src/reader_e2e.rs`).
# This script checks that the real desktop entrypoint replays a JSON script.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
FIXTURE="${REPO_ROOT}/apps/folio/tests/fixtures/e2e-reader.epub"

if [[ ! -f "${FIXTURE}" ]]; then
  echo "e2e-desktop: missing fixture ${FIXTURE}" >&2
  exit 1
fi

WORKDIR="$(mktemp -d)"
trap 'rm -rf "${WORKDIR}"' EXIT

cat >"${WORKDIR}/tap.json" <<'JSON'
[{"t": 0.3, "type": "tap", "x": 380, "y": 800, "wait_s": 0.2}]
JSON

cargo run -q -p folio -- "${FIXTURE}" \
  --theme light --scale 2.625 --settle \
  --script "${WORKDIR}/tap.json" \
  --at 0.5 \
  --tree "${WORKDIR}/tree.json" >/dev/null

if ! grep -q '"key": "reader"' "${WORKDIR}/tree.json"; then
  echo "e2e-desktop: --script run did not reach the reading screen" >&2
  exit 1
fi

echo "e2e-desktop OK (--script smoke)"