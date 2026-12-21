#!/usr/bin/env bash
# Emulator e2e for L7/A1/A5 (google_apis + DocumentsUI). Exits non-zero on failure.
# Artifacts: target/android-e2e/
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
cd "${REPO}"

if [[ -f /etc/profile.d/folio-android-sdk.sh ]]; then
  # shellcheck source=/dev/null
  source /etc/profile.d/folio-android-sdk.sh
fi
: "${ANDROID_HOME:?ANDROID_HOME not set}"
export PATH="${ANDROID_HOME}/emulator:${ANDROID_HOME}/platform-tools:${PATH}"
export ANDROID_I_WANT_MY_TCG="${ANDROID_I_WANT_MY_TCG:-yes}"

OUT="${REPO}/target/android-e2e"
FIXTURES="${REPO}/target/android-fixtures"
mkdir -p "${OUT}"
UI_XML_DEVICE="/sdcard/folio-e2e-ui.xml"
FILES_ACTIVITY="com.google.android.documentsui/com.android.documentsui.files.FilesActivity"
BUG1_COMMIT="${FOLIO_BUG1_COMMIT:-3c2c5e5}"
# Long enough to survive uiautomator cold-open; idle countdown starts after reading chrome.
IDLE_OVERRIDE_MS="${FOLIO_E2E_IDLE_MS:-20000}"
IDLE_WAIT_SEC="${FOLIO_E2E_IDLE_WAIT_SEC:-$((IDLE_OVERRIDE_MS / 1000 + 3))}"
BUG1_WORKTREE=""

fail() {
  echo "android-emulator-verify: FAILED: $*" >&2
  exit 1
}

bug1_cleanup() {
  if [[ -n "${BUG1_WORKTREE}" && -d "${BUG1_WORKTREE}" ]]; then
    git worktree remove -f "${BUG1_WORKTREE}" 2>/dev/null || true
    BUG1_WORKTREE=""
  fi
}

wait_boot() {
  adb wait-for-device
  local deadline=$((SECONDS + 45 * 60))
  until adb shell getprop sys.boot_completed 2>/dev/null | grep -q 1; do
    [[ "${SECONDS}" -lt "${deadline}" ]] || fail "boot timeout"
    sleep 5
  done
}

require_documents_ui() {
  adb shell pm path com.google.android.documentsui >/dev/null 2>&1 \
    || fail "need google_apis image (com.google.android.documentsui); aosp_atd is not enough"
}

device_abi() {
  local abi
  abi="$(adb shell getprop ro.product.cpu.abi | tr -d '\r')"
  case "${abi}" in
    x86_64) echo "x86_64" ;;
    arm64-v8a) echo "arm64-v8a" ;;
    *) echo "x86_64,arm64-v8a" ;;
  esac
}

folio_window_block() {
  adb shell dumpsys window windows | awk '
    /Window\{.*app\.folio\/app\.folio\.FolioActivity/ {
      capture = 1
      print
      next
    }
    capture {
      if (/^  Window /) {
        exit
      }
      if (/^  [A-Za-z]/ && !/^    /) {
        exit
      }
      print
    }
  '
}

try_assert_folio_focused() {
  adb shell dumpsys window | grep -q 'mCurrentFocus=.*app\.folio/app\.folio\.FolioActivity'
}

wait_for_folio_focus() {
  local tries=0
  until try_assert_folio_focused; do
    tries=$((tries + 1))
    [[ "${tries}" -lt 60 ]] || return 1
    sleep 2
  done
  return 0
}

try_assert_reading_chrome() {
  local block
  block="$(folio_window_block)"
  [[ -n "${block}" ]] || return 1
  echo "${block}" | grep -qE 'fl=.*KEEP_SCREEN_ON' || return 1
  echo "${block}" | grep -qE 'type=statusBars.*visible=false' || return 1
  echo "${block}" | grep -qE 'type=navigationBars.*visible=false' || return 1
  return 0
}

assert_reading_chrome() {
  try_assert_reading_chrome || fail "reading chrome not met (KEEP_SCREEN_ON / hidden bars)"
}

assert_home_chrome() {
  local block
  block="$(folio_window_block)"
  echo "${block}" | grep -qE 'fl=.*KEEP_SCREEN_ON' && fail "KEEP_SCREEN_ON set on home"
  echo "${block}" | grep -qE 'type=statusBars.*visible=true' \
    || fail "statusBars not visible on home"
}

ui_dump_pull() {
  adb shell uiautomator dump "${UI_XML_DEVICE}" >/dev/null
  adb pull "${UI_XML_DEVICE}" "${OUT}/ui.xml" >/dev/null
}

ui_tap_text() {
  local needle="$1"
  ui_dump_pull
  local xy
  xy="$(python3 - "${OUT}/ui.xml" "${needle}" <<'PY'
import re
import sys
import xml.etree.ElementTree as ET

tree = ET.parse(sys.argv[1])
needle = sys.argv[2].lower()
for el in tree.iter("node"):
    text = (el.get("text") or "") + " " + (el.get("content-desc") or "")
    if needle in text.lower():
        b = el.get("bounds")
        if not b:
            continue
        m = re.match(r"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", b)
        if not m:
            continue
        x1, y1, x2, y2 = map(int, m.groups())
        print(f"{(x1 + x2) // 2} {(y1 + y2) // 2}")
        sys.exit(0)
sys.exit(1)
PY
)" || return 1
  adb shell input tap ${xy}
  return 0
}

dismiss_overlays() {
  local depth="${1:-0}"
  [[ "${depth}" -lt 8 ]] || return 0
  ui_dump_pull || return 0

  if grep -qiE 'open with|choose|open with' "${OUT}/ui.xml" 2>/dev/null; then
    if grep -qi 'folio' "${OUT}/ui.xml" 2>/dev/null; then
      ui_tap_text "Folio" && sleep 2
      ui_dump_pull || true
    fi
  fi
  if grep -qiE 'just once' "${OUT}/ui.xml" 2>/dev/null; then
    ui_tap_text "Just once" || ui_tap_text "just once" || true
    sleep 2
    ui_dump_pull || true
  fi
  if grep -qi 'Viewing full screen' "${OUT}/ui.xml" 2>/dev/null; then
    ui_tap_text "OK" || adb shell input keyevent KEYCODE_BACK || true
    sleep 1
    return 0
  fi
  if grep -qiE 'open with|choose' "${OUT}/ui.xml" 2>/dev/null; then
    dismiss_overlays "$((depth + 1))"
  fi
}

try_open_downloads_and_tap_epub() {
  local filename="$1"
  adb shell am start -n "${FILES_ACTIVITY}" >/dev/null
  sleep 4
  ui_tap_text "${filename}" || return 1
  sleep 2
  dismiss_overlays 0
  sleep 3
  wait_for_folio_focus || return 1
  return 0
}

open_downloads_and_tap_epub() {
  try_open_downloads_and_tap_epub "$1" \
    || fail "could not open ${1} via DocumentsUI"
}

clear_debug_idle_ms() {
  if adb shell run-as app.folio true >/dev/null 2>&1; then
    adb shell run-as app.folio sh -c 'rm -f cache/folio_debug_idle_ms' 2>/dev/null || true
  fi
}

write_debug_idle_ms() {
  if ! adb shell run-as app.folio true >/dev/null 2>&1; then
    fail "idle e2e needs a debuggable APK (local only): add android:debuggable=\"true\" to <application> in apps/folio/AndroidManifest.xml, rebuild, run verify, then revert before release. See docs/android/verification.md"
  fi
  adb shell run-as app.folio sh -c "echo ${IDLE_OVERRIDE_MS} > cache/folio_debug_idle_ms"
}

build_install_folio() {
  local abi="$1"
  local root="${2:-${REPO}}"
  (cd "${root}" && rune android build -p folio --abi "${abi}")
  adb install -r "${root}/target/android/folio/folio-universal.apk"
}

push_fixtures() {
  bash scripts/build-fixture-epub.sh
  adb shell mkdir -p /sdcard/Download
  adb push "${FIXTURES}/test.epub" /sdcard/Download/test.epub
  adb push "${FIXTURES}/second.epub" /sdcard/Download/second.epub
}

cold_content_open() {
  adb shell am force-stop app.folio
  push_fixtures
  open_downloads_and_tap_epub "test.epub"
  dismiss_overlays 0
  assert_reading_chrome
  folio_window_block >"${OUT}/dumpsys-reading.txt"
  adb exec-out screencap -p >"${OUT}/cold-content-reader.png"
}

warm_open_second_book() {
  open_downloads_and_tap_epub "second.epub"
  dismiss_overlays 0
  assert_folio_focused_via_wait
  assert_reading_chrome
  adb exec-out screencap -p >"${OUT}/warm-second-book.png"
}

assert_folio_focused_via_wait() {
  wait_for_folio_focus || fail "FolioActivity not in focus"
}

stale_marker_home() {
  assert_reading_chrome
  adb shell am force-stop app.folio
  sleep 1
  adb shell monkey -p app.folio -c android.intent.category.LAUNCHER 1 >/dev/null
  sleep 4
  assert_folio_focused_via_wait
  assert_home_chrome
  folio_window_block >"${OUT}/dumpsys-home.txt"
  adb exec-out screencap -p >"${OUT}/home-after-force-stop.png"
}

idle_clears_keep_awake() {
  clear_debug_idle_ms
  write_debug_idle_ms
  adb shell am force-stop app.folio
  push_fixtures
  open_downloads_and_tap_epub "test.epub"
  dismiss_overlays 0
  assert_reading_chrome
  sleep "${IDLE_WAIT_SEC}"
  local block
  block="$(folio_window_block)"
  echo "${block}" | grep -qE 'fl=.*KEEP_SCREEN_ON' \
    && fail "KEEP_SCREEN_ON still set after ${IDLE_WAIT_SEC}s idle"
  folio_window_block >"${OUT}/dumpsys-after-idle.txt"
  clear_debug_idle_ms
}

bug1_regression() {
  local abi
  abi="$(device_abi)"
  clear_debug_idle_ms
  BUG1_WORKTREE="${OUT}/bug1-worktree"
  rm -rf "${BUG1_WORKTREE}"
  trap bug1_cleanup EXIT
  git worktree add -f "${BUG1_WORKTREE}" "${BUG1_COMMIT}"
  build_install_folio "${abi}" "${BUG1_WORKTREE}"
  adb shell am force-stop app.folio

  local bug1_failed=0
  if try_open_downloads_and_tap_epub "test.epub"; then
    if try_assert_reading_chrome; then
      bug1_failed=1
    fi
  fi

  bug1_cleanup
  trap - EXIT

  if [[ "${bug1_failed}" -eq 1 ]]; then
    build_install_folio "${abi}" "${REPO}"
    fail "bug1: ${BUG1_COMMIT} unexpectedly reached reading chrome on cold content://"
  fi

  build_install_folio "${abi}" "${REPO}"
  adb shell am force-stop app.folio
  cold_content_open
  printf 'bug1: %s failed reading chrome; HEAD passed cold content://\n' "${BUG1_COMMIT}" \
    >"${OUT}/bug1-result.txt"
}

main() {
  [[ -n "$(adb devices | awk '/device$/{print $1; exit}')" ]] \
    || fail "no adb device; start google_apis AVD (e.g. folio_l7)"
  wait_boot
  require_documents_ui
  clear_debug_idle_ms
  build_install_folio "$(device_abi)"
  cold_content_open
  warm_open_second_book
  stale_marker_home
  idle_clears_keep_awake
  bug1_regression
  echo "android-emulator-verify: OK — artifacts in ${OUT}/"
}

main "$@"