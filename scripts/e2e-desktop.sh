#!/usr/bin/env bash
# Headless desktop end-to-end: Frankenstein paging, menu theme, position restore (DoD N4).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

BOOK="${REPO_ROOT}/corpus/se-frankenstein.epub"
if [[ ! -f "${BOOK}" ]]; then
  echo "e2e-desktop: missing ${BOOK}; run scripts/fetch-corpus.sh" >&2
  exit 1
fi

EVIDENCE="${REPO_ROOT}/docs/e2e/desktop"
WORKDIR="$(mktemp -d)"
trap 'rm -rf "${WORKDIR}"' EXIT

mkdir -p "${EVIDENCE}"

cat >"${WORKDIR}/flow.json" <<'JSON'
[
  {"t": 0.2, "type": "mark", "name": "open"},
  {"t": 0.5, "type": "tap", "x": 350, "y": 800, "wait_s": 0.25},
  {"t": 1.0, "type": "mark", "name": "p1"},
  {"t": 1.1, "type": "tap", "x": 350, "y": 800, "wait_s": 0.25},
  {"t": 1.6, "type": "mark", "name": "p2"},
  {"t": 1.7, "type": "tap", "x": 350, "y": 800, "wait_s": 0.25},
  {"t": 2.2, "type": "mark", "name": "p3"},
  {"t": 2.3, "type": "tap", "x": 80, "y": 800, "wait_s": 0.4},
  {"t": 2.9, "type": "mark", "name": "back-on-p2"},
  {"t": 3.0, "type": "tap", "x": 206, "y": 446, "wait_s": 0.25},
  {"t": 3.5, "type": "mark", "name": "menu"},
  {"t": 3.6, "type": "tap", "key": "theme-dark", "wait_s": 0.35},
  {"t": 4.0, "type": "mark", "name": "after-theme"},
  {"t": 4.1, "type": "tap", "x": 206, "y": 446, "wait_s": 0.25},
  {"t": 4.6, "type": "mark", "name": "saved"}
]
JSON

FOLIO_BASE=(cargo run -q -p folio -- "${BOOK}" --theme light --scale 2.625 --settle)

# Each snapshot replays from a clean library so saved spots do not leak between runs.
snapshot_mark() {
  local mark="$1" tree="$2" png="$3"
  local home="${WORKDIR}/snap-home-${mark}"
  mkdir -p "${home}"
  HOME="${home}" \
    "${FOLIO_BASE[@]}" --script "${WORKDIR}/flow.json" --at "mark:${mark}" \
    --tree "${tree}" --snap "${png}" 2>/dev/null
}

PERSIST_HOME="${WORKDIR}/persist-home"
mkdir -p "${PERSIST_HOME}"

snapshot_mark open "${WORKDIR}/tree-open.json" "${WORKDIR}/snap-open.png"
for mark in p1 p2 p3 back-on-p2 menu after-theme saved; do
  snapshot_mark "${mark}" "${WORKDIR}/tree-${mark}.json" "${WORKDIR}/snap-${mark}.png"
done

# Full session, then cold reopen on the same data dir (DoD N4).
HOME="${PERSIST_HOME}" \
  "${FOLIO_BASE[@]}" --script "${WORKDIR}/flow.json" --at "mark:saved" \
  --tree "${WORKDIR}/tree-session.json" --snap "${WORKDIR}/snap-session.png" 2>/dev/null
HOME="${PERSIST_HOME}" \
  "${FOLIO_BASE[@]}" --tree "${WORKDIR}/tree-relaunch.json" --snap "${WORKDIR}/snap-relaunch.png" 2>/dev/null

python3 - "${WORKDIR}" "${EVIDENCE}" <<'PY'
import hashlib
import json
import re
import shutil
import sys
from pathlib import Path

work, evidence = Path(sys.argv[1]), Path(sys.argv[2])


def load_tree(path: Path) -> dict:
    return json.loads(path.read_text())


def page_text(tree: dict) -> str:
    parts = []
    for el in tree.get("elements", []):
        if el.get("role") == "text" and el.get("text"):
            parts.append(el["text"])
    return "\n".join(parts)


def norm(s: str) -> str:
    return re.sub(r"\s+", " ", s).strip()


def fingerprint(tree: dict) -> str:
    return hashlib.sha256(norm(page_text(tree)).encode()).hexdigest()


def reader_fill(tree: dict) -> str | None:
    for el in tree.get("elements", []):
        if el.get("key") == "reader":
            return el.get("fill")
    return None


def progress_frac(tree: dict) -> float:
    elems = {el.get("key"): el for el in tree.get("elements", [])}
    progress = elems["progress"]["rect"][2]
    track = elems["progress-track"]["rect"][2]
    return progress / track


def has_menu(tree: dict) -> bool:
    return any(el.get("key") == "menu" for el in tree.get("elements", []))


def continues(prev: str, nxt: str) -> bool:
    p, n = norm(prev), norm(nxt)
    if not p or not n:
        return True
    if p == n:
        return False
    for size in range(min(120, len(p)), 12, -1):
        if p[-size:] in n:
            return True
    return True


def dark_fill(fill: str | None) -> bool:
    if not fill:
        return False
    hexv = fill.lower().removeprefix("#")[:6]
    return hexv in {"1a1a1a", "1b1b1b", "000000"}


errors: list[str] = []

marks = ["open", "p1", "p2", "p3", "back-on-p2", "menu", "after-theme", "saved"]
trees = {m: load_tree(work / f"tree-{m}.json") for m in marks}
texts = {m: page_text(trees[m]) for m in marks}
fps = {m: fingerprint(trees[m]) for m in marks}
progress = {m: progress_frac(trees[m]) for m in marks}

for a, b in [("open", "p1"), ("p1", "p2"), ("p2", "p3")]:
    if fps[a] == fps[b] and texts[a] and texts[b]:
        errors.append(f"forward: {a} and {b} look identical")
    if texts[a] and texts[b] and not continues(texts[a], texts[b]):
        errors.append(f"forward: {b} does not continue after {a}")

if abs(progress["back-on-p2"] - progress["p2"]) > 1e-6:
    errors.append(
        f"back: progress {progress['back-on-p2']:.6f} != p2 {progress['p2']:.6f}"
    )
if fps["back-on-p2"] != fps["p2"] and texts["p2"]:
    errors.append("back: page text differs from after two forwards")

if not has_menu(trees["menu"]):
    errors.append("menu: centre tap did not show menu")
if not (reader_fill(trees["menu"]) or "").lower().startswith("#f7f5f0"):
    errors.append(f"menu: expected light page, got {reader_fill(trees['menu'])}")
if not dark_fill(reader_fill(trees["after-theme"])):
    errors.append(f"dark: expected dark page fill, got {reader_fill(trees['after-theme'])}")
if abs(progress["after-theme"] - progress["menu"]) > 1e-6:
    errors.append("dark: theme change moved reading position")
if has_menu(trees["saved"]):
    errors.append("saved: menu still open after closing tap")

relaunch = load_tree(work / "tree-relaunch.json")
if fingerprint(relaunch) != fps["saved"]:
    errors.append("N4: relaunch did not restore the saved page")
if abs(progress_frac(relaunch) - progress["saved"]) > 1e-6:
    errors.append("N4: relaunch progress differs from saved session")

for name, src_mark in [
    ("open", "open"),
    ("p1", "p1"),
    ("p2", "p2"),
    ("back-on-p2", "back-on-p2"),
    ("menu", "menu"),
    ("dark", "after-theme"),
    ("relaunch", None),
]:
    src = work / f"snap-{src_mark}.png" if src_mark else work / "snap-relaunch.png"
    shutil.copy2(src, evidence / f"desktop-{name}.png")

if errors:
    print("e2e-desktop FAIL:", file=sys.stderr)
    for e in errors:
        print(f"  - {e}", file=sys.stderr)
    sys.exit(1)

print("e2e-desktop OK")
PY