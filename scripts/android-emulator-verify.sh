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
export ANDROID_I_WANT_MY_TCG="${ANDROID_I_WANT_MY_TCG:-yes}"

OUT="${REPO}/target/android-e2e"
mkdir -p "${OUT}"
UI_XML_DEVICE="/sdcard/folio-e2e-ui.xml"
FILES_ACTIVITY="com.google.android.documentsui/com.android.documentsui.files.FilesActivity"
BUG1_COMMIT="${FOLIO_BUG1_COMMIT:-3c2c5e5}"
IDLE_OVERRIDE_MS="${FOLIO_E2E_IDLE_MS:-5000}"

fail() {
  echo "android-emulator-verify: FAILED: $*" >&2
  exit 1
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

folia_window_block() {
  adb shell dumpsys window windows | sed -n '/Window{.*app\.folio\/app\.folio\.FolioActivity/,/^  Window /p'
}

assert_folio_focused() {
  local tries=0
  until adb shell dumpsys window | grep -q 'mCurrentFocus=.*app\.folio/app\.folio\.FolioActivity'; do
    tries=$((tries + 1))
    [[ "${tries}" -lt 60 ]] || fail "FolioActivity not in focus"
    sleep 2
  done
}

assert_reading_chrome() {
  local block
  block="$(folia_window_block)"
  echo "${block}" | grep -qE 'fl=.*KEEP_SCREEN_ON' \
    || fail "KEEP_SCREEN_ON missing on FolioActivity"
  echo "${block}" | grep -qE 'type=statusBars.*visible=false' \
    || fail "statusBars not hidden (visible=false)"
  echo "${block}" | grep -qE 'type=navigationBars.*visible=false' \
    || fail "navigationBars not hidden (visible=false)"
}

assert_home_chrome() {
  local block
  block="$(folia_window_block)"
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
)" || fail "ui tap: no node matching '${needle}'"
  adb shell input tap ${xy}
}

dismiss_overlays() {
  ui_dump_pull || return 0
  if grep -qiE 'just once' "${OUT}/ui.xml" 2>/dev/null; then
    ui_tap_text "Just once" || ui_tap_text "just once" || true
    sleep 2
  fi
  if grep -qi 'folio' "${OUT}/ui.xml" 2>/dev/null; then
    if grep -qiE 'choose|chooser|open with' "${OUT}/ui.xml" 2>/dev/null; then
      ui_tap_text "Folio" || true
      sleep 2
      dismiss_overlays
    fi
  fi
  if grep -qi 'Viewing full screen' "${OUT}/ui.xml" 2>/dev/null; then
    ui_tap_text "OK" || adb shell input keyevent KEYCODE_BACK || true
    sleep 1
  fi
}

open_downloads_and_tap_epub() {
  local filename="$1"
  adb shell am start -n "${FILES_ACTIVITY}" >/dev/null
  sleep 4
  ui_tap_text "${filename}"
  sleep 2
  dismiss_overlays
  sleep 3
  assert_folio_focused
}

write_debug_idle_ms() {
  adb shell run-as app.folio true >/dev/null 2>&1 \
    || fail "app.folio not debuggable — set android:debuggable on <application> for idle e2e"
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
  adb push fixtures/android/test.epub /sdcard/Download/test.epub
  adb push fixtures/android/second.epub /sdcard/Download/second.epub
}

cold_content_open() {
  adb shell am force-stop app.folio
  push_fixtures
  open_downloads_and_tap_epub "test.epub"
  dismiss_overlays
  assert_reading_chrome
  folia_window_block >"${OUT}/dumpsys-reading.txt"
  adb exec-out screencap -p >"${OUT}/cold-content-reader.png"
}

warm_open_second_book() {
  open_downloads_and_tap_epub "second.epub"
  dismiss_overlays
  assert_folio_focused
  assert_reading_chrome
  adb exec-out screencap -p >"${OUT}/warm-second-book.png"
}

idle_clears_keep_awake() {
  write_debug_idle_ms
  adb shell am force-stop app.folio
  cold_content_open
  sleep "$((IDLE_OVERRIDE_MS / 1000 + 2))"
  local block
  block="$(folia_window_block)"
  echo "${block}" | grep -qE 'fl=.*KEEP_SCREEN_ON' \
    && fail "KEEP_SCREEN_ON still set after ${IDLE_OVERRIDE_MS}ms idle"
  folia_window_block >"${OUT}/dumpsys-after-idle.txt"
}

stale_marker_home() {
  adb shell am force-stop app.folio
  adb shell run-as app.folio sh -c 'echo reading > cache/folio_session'
  adb shell monkey -p app.folio -c android.intent.category.LAUNCHER 1 >/dev/null
  sleep 4
  assert_folio_focused
  assert_home_chrome
  folia_window_block >"${OUT}/dumpsys-home.txt"
  adb exec-out screencap -p >"${OUT}/home-after-force-stop.png"
}

bug1_regression() {
  local wt="${OUT}/bug1-worktree"
  local abi
  abi="$(device_abi)"
  rm -rf "${wt}"
  git worktree add -f "${wt}" "${BUG1_COMMIT}"
  build_install_folio "${abi}" "${wt}"
  adb shell am force-stop app.folio
  set +e
  open_downloads_and_tap_epub "test.epub"
  set -e
  if assert_reading_chrome 2>/dev/null; then
    git worktree remove -f "${wt}" 2>/dev/null || true
    fail "bug1: ${BUG1_COMMIT} unexpectedly reached reading chrome on cold content://"
  fi
  git worktree remove -f "${wt}"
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
  build_install_folio "$(device_abi)"
  cold_content_open
  warm_open_second_book
  idle_clears_keep_awake
  stale_marker_home
  bug1_regression
  echo "android-emulator-verify: OK — artifacts in ${OUT}/"
}

main "$@"