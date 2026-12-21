#!/usr/bin/env bash
# Android emulator E2E for Folio (S24 FE geometry). Writes evidence under target/e2e/android/.
#
# macOS (Apple Silicon): install Android Studio, set ANDROID_HOME, install
# system-images;android-35;google_apis;arm64-v8a, then run this script (KVM not required).
# Linux CI without /dev/kvm needs TCG and may not finish booting; the script exits clearly.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

AVD_NAME="folio-s24fe-e2e"
PACKAGE="app.folio"
INSPECT_SOCKET="localabstract:rune-inspect"
INSPECT_TCP="tcp://127.0.0.1:9222"
SERIAL="emulator-5554"
# S24 FE: 412×892 dp at scale 2.625 → 1080×2340 px (see apps/folio/src/reader_e2e.rs).
SKIN="1080x2340"

BOOK="${REPO_ROOT}/apps/folio/tests/fixtures/e2e-reader.epub"
EVIDENCE="${REPO_ROOT}/target/e2e/android"
WORKDIR="$(mktemp -d)"

trap 'cleanup' EXIT

cleanup() {
  adb -s "${SERIAL}" forward --remove "tcp:9222" 2>/dev/null || true
  adb -s "${SERIAL}" emu kill 2>/dev/null || true
  rm -rf "${WORKDIR}"
}

require_cmd() {
  command -v "$1" >/dev/null 2>&1 || {
    echo "e2e-android: missing required command: $1" >&2
    exit 1
  }
}

setup_sdk() {
  if [[ -f /etc/profile.d/folio-android-sdk.sh ]]; then
    # shellcheck source=/dev/null
    source /etc/profile.d/folio-android-sdk.sh
  fi
  if [[ -z "${ANDROID_HOME:-}" ]]; then
    echo "e2e-android: set ANDROID_HOME to your Android SDK (Android Studio on macOS)." >&2
    exit 1
  fi
  export PATH="${ANDROID_HOME}/platform-tools:${ANDROID_HOME}/emulator:${ANDROID_HOME}/cmdline-tools/latest/bin:${PATH}"
  require_cmd adb
  require_cmd avdmanager
  require_cmd sdkmanager
  require_cmd jq
  require_cmd rune
}

host_abi() {
  case "$(uname -m)" in
    aarch64|arm64) echo "arm64-v8a" ;;
    x86_64|amd64) echo "x86_64" ;;
    *)
      echo "e2e-android: unsupported host CPU $(uname -m)" >&2
      exit 1
      ;;
  esac
}

system_image_for() {
  local abi="$1"
  echo "system-images;android-35;google_apis;${abi}"
}

emu_accel_flags() {
  if [[ -e /dev/kvm ]]; then
    echo "-accel on"
  else
    export ANDROID_I_WANT_MY_TCG=yes
    echo "-accel off"
  fi
}

create_avd_if_needed() {
  local abi="$1"
  local image
  image="$(system_image_for "${abi}")"
  if ! sdkmanager --list_installed 2>/dev/null | grep -q "${image}"; then
    yes | sdkmanager emulator "${image}"
  fi
  if avdmanager list avd 2>/dev/null | grep -q "Name: ${AVD_NAME}"; then
    return 0
  fi
  echo no | avdmanager create avd \
    -n "${AVD_NAME}" \
    -k "${image}" \
    --abi "google_apis/${abi}"
}

boot_emulator() {
  local accel
  accel="$(emu_accel_flags)"
  # shellcheck disable=SC2086
  "${ANDROID_HOME}/emulator/emulator" \
    -avd "${AVD_NAME}" \
    ${accel} \
    -skin "${SKIN}" \
    -no-audio -no-boot-anim \
    -gpu swiftshader_indirect \
    -no-snapshot-save -no-metrics \
    &>"${WORKDIR}/emulator.log" &
  local pid=$!
  sleep 2
  if ! kill -0 "${pid}" 2>/dev/null; then
    echo "e2e-android: emulator failed to start; see ${WORKDIR}/emulator.log" >&2
    sed -n '1,30p' "${WORKDIR}/emulator.log" >&2 || true
    exit 2
  fi
  adb wait-for-device
  local waited=0
  until adb -s "${SERIAL}" shell getprop sys.boot_completed 2>/dev/null | grep -q 1; do
    sleep 2
    waited=$((waited + 2))
    if ((waited > 420)); then
      echo "e2e-android: emulator did not boot within ${waited}s" >&2
      exit 2
    fi
  done
}

progress_frac() {
  local tree_file="$1"
  local progress track
  progress="$(jq -r '.elements[] | select(.key == "progress") | .rect[2]' "${tree_file}" | head -1)"
  track="$(jq -r '.elements[] | select(.key == "progress-track") | .rect[2]' "${tree_file}" | head -1)"
  awk -v p="${progress}" -v t="${track}" 'BEGIN { if (t+0 == 0) exit 1; printf "%.8f\n", p/t }'
}

tree_has_key() {
  jq -e --arg k "$2" '.elements[] | select(.key == $k)' "$1" >/dev/null
}

inspect_tree() {
  local out="$1"
  rune inspect --socket "${INSPECT_TCP}" tree >"${out}"
}

wait_inspect() {
  local n=0
  until rune inspect --socket "${INSPECT_TCP}" hello >/dev/null 2>&1; do
    sleep 1
    n=$((n + 1))
    if ((n > 60)); then
      echo "e2e-android: inspect socket not ready" >&2
      exit 1
    fi
  done
}

adb_tap_px() {
  adb -s "${SERIAL}" shell input tap "$1" "$2"
}

# Physical px: dp × 2.625 (from apps/folio/tests/reader_e2e.rs `e2e_android_menu_coords_for_documentation`).
TAP_FWD_X=$((380 * 2625 / 1000))
TAP_FWD_Y=$((800 * 2625 / 1000))
TAP_BACK_X=$((30 * 2625 / 1000))
TAP_BACK_Y=$((400 * 2625 / 1000))
TAP_MENU_X=$((206 * 2625 / 1000))
TAP_MENU_Y=$((446 * 2625 / 1000))
TAP_THEME_DARK_X=507
TAP_THEME_DARK_Y=2165

launch_epub() {
  adb -s "${SERIAL}" shell am start -a android.intent.action.VIEW \
    -t application/epub+zip \
    -d "file:///data/user/0/${PACKAGE}/files/book.epub" \
    -p "${PACKAGE}" \
    --es dev.rune.INSPECT_SOCKET "${INSPECT_SOCKET}" >/dev/null
}

fail() {
  echo "e2e-android FAIL: $*" >&2
  exit 1
}

main() {
  setup_sdk
  mkdir -p "${EVIDENCE}"

  if [[ ! -f "${BOOK}" ]]; then
    fail "missing fixture ${BOOK}"
  fi

  local abi
  abi="$(host_abi)"
  create_avd_if_needed "${abi}"
  boot_emulator

  echo "e2e-android: build (${abi})…"
  rune android build -p folio --abi "${abi}"
  local apk="${REPO_ROOT}/target/android/folio/folio-${abi}.apk"
  if [[ ! -f "${apk}" ]]; then
    apk="$(find "${REPO_ROOT}/target/android" -name "*${abi}*.apk" | head -1)"
  fi
  adb -s "${SERIAL}" install -r "${apk}"

  adb -s "${SERIAL}" push "${BOOK}" /data/local/tmp/book.epub
  adb -s "${SERIAL}" shell run-as "${PACKAGE}" cp /data/local/tmp/book.epub files/book.epub

  adb -s "${SERIAL}" forward "tcp:9222" "${INSPECT_SOCKET}"
  launch_epub
  sleep 3
  wait_inspect

  inspect_tree "${WORKDIR}/tree-open.json"
  tree_has_key "${WORKDIR}/tree-open.json" "reader" || fail "reading screen did not open"
  local p0
  p0="$(progress_frac "${WORKDIR}/tree-open.json")" || fail "progress bar missing on open"

  adb_tap_px "${TAP_FWD_X}" "${TAP_FWD_Y}"
  sleep 1
  inspect_tree "${WORKDIR}/tree-fwd.json"
  local p1
  p1="$(progress_frac "${WORKDIR}/tree-fwd.json")" || fail "progress after forward"
  awk -v a="${p0}" -v b="${p1}" 'BEGIN { exit !(b > a + 1e-6) }' || fail "forward tap did not advance progress (${p0} -> ${p1})"

  adb_tap_px "${TAP_BACK_X}" "${TAP_BACK_Y}"
  sleep 1
  inspect_tree "${WORKDIR}/tree-back.json"
  local p_back
  p_back="$(progress_frac "${WORKDIR}/tree-back.json")" || fail "progress after back"
  awk -v want="${p0}" -v mid="${p1}" -v got="${p_back}" \
    'BEGIN { exit !(got + 0.0001 >= want && got + 0.0001 < mid) }' \
    || fail "back tap did not return toward the previous page"

  adb_tap_px "${TAP_MENU_X}" "${TAP_MENU_Y}"
  sleep 1
  inspect_tree "${WORKDIR}/tree-menu.json"
  tree_has_key "${WORKDIR}/tree-menu.json" "menu" || fail "centre tap did not open menu"
  local p_menu
  p_menu="$(progress_frac "${WORKDIR}/tree-menu.json")"

  adb_tap_px "${TAP_THEME_DARK_X}" "${TAP_THEME_DARK_Y}"
  sleep 1
  inspect_tree "${WORKDIR}/tree-dark.json"
  awk -v a="${p_menu}" -v b="$(progress_frac "${WORKDIR}/tree-dark.json")" 'BEGIN { exit !( (a-b)*(a-b) < 1e-12 ) }' \
    || fail "theme change moved reading position"

  adb -s "${SERIAL}" shell am force-stop "${PACKAGE}"
  sleep 1
  launch_epub
  sleep 3
  inspect_tree "${WORKDIR}/tree-relaunch.json"
  local p_relaunch
  p_relaunch="$(progress_frac "${WORKDIR}/tree-relaunch.json")" || fail "progress after relaunch"
  awk -v a="${p_back}" -v b="${p_relaunch}" 'BEGIN { exit !( (a-b)*(a-b) < 1e-12 ) }' \
    || fail "DoD N4: relaunch progress ${p_relaunch} != saved ${p_back}"

  adb -s "${SERIAL}" shell am force-stop "${PACKAGE}"
  adb -s "${SERIAL}" shell monkey -p "${PACKAGE}" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1 || true
  sleep 2

  adb -s "${SERIAL}" shell am force-stop "${PACKAGE}"
  adb -s "${SERIAL}" shell am start -a android.intent.action.VIEW \
    -t application/epub+zip \
    -d "content://media/external/file/999/fake.epub" \
    -p "${PACKAGE}" >/dev/null 2>&1 || true
  sleep 2

  # Evidence: crop the reader pane (approximate dp insets → px) to avoid status-bar clock drift.
  rune inspect --socket "${INSPECT_TCP}" snap "${WORKDIR}/snap.png" 2>/dev/null || true
  if [[ -f "${WORKDIR}/snap.png" ]]; then
    if command -v ffmpeg >/dev/null 2>&1; then
      ffmpeg -y -loglevel error -i "${WORKDIR}/snap.png" \
        -vf "crop=1080:2200:0:120" "${EVIDENCE}/android-reader-crop.png"
    else
      cp "${WORKDIR}/snap.png" "${EVIDENCE}/android-reader-crop.png"
    fi
  fi

  echo "e2e-android OK (evidence in ${EVIDENCE})"
}

main "$@"