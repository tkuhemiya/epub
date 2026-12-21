#!/usr/bin/env bash
# Emulator checks for L7/A1/A5 (no KVM: TCG via ANDROID_I_WANT_MY_TCG=yes).
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=/dev/null
source /etc/profile.d/folio-android-sdk.sh
cd "${REPO}"

AVD_NAME="${FOLIO_AVD_NAME:-folio_atd30}"
API="${FOLIO_EMU_API:-30}"
ABI="x86_64"
SYSIMG="system-images;android-${API};aosp_atd;${ABI}"
EMULATOR="${ANDROID_HOME}/emulator/emulator"
SDKM="${ANDROID_HOME}/cmdline-tools/latest/bin/sdkmanager"
AVDM="${ANDROID_HOME}/cmdline-tools/latest/bin/avdmanager"
OUT="${REPO}/docs/android"
mkdir -p "${OUT}"
LOG="${OUT}/emulator.log"

export ANDROID_I_WANT_MY_TCG=yes

install_sdk() {
  set +o pipefail
  yes | "${SDKM}" --licenses >/dev/null 2>&1 || true
  set -o pipefail
  "${SDKM}" "emulator" "platform-tools" "${SYSIMG}"
}

create_avd_if_needed() {
  if "${AVDM}" list avd 2>/dev/null | grep -q "Name: ${AVD_NAME}"; then
    return 0
  fi
  echo no | "${AVDM}" create avd -n "${AVD_NAME}" -k "${SYSIMG}" -d "pixel_4" --force
}

wait_boot() {
  local deadline=$((SECONDS + 45 * 60))
  until adb wait-for-device 2>/dev/null; do
  :
  done
  until [[ "${SECONDS}" -ge "${deadline}" ]]; do
    if adb shell getprop sys.boot_completed 2>/dev/null | grep -q 1; then
      adb shell input keyevent 82 || true
      return 0
    fi
    sleep 5
  done
  echo "emulator boot timed out after 45 minutes" >&2
  tail -50 "${LOG}" >&2
  exit 1
}

build_apk() {
  rune android build -p folio --abi x86_64
}

snap() {
  local name="$1"
  adb exec-out screencap -p > "${OUT}/${name}.png"
}

main() {
  install_sdk
  create_avd_if_needed
  pkill -f "emulator.*${AVD_NAME}" 2>/dev/null || true
  pkill -f "emulator.*folio_" 2>/dev/null || true
  sleep 2
  env ANDROID_I_WANT_MY_TCG=yes "${EMULATOR}" -avd "${AVD_NAME}" \
    -accel off \
    -no-window -no-audio -no-boot-anim \
    -gpu swiftshader_indirect \
    -memory 3072 \
    -cores "$(nproc)" \
    -no-snapshot \
    >"${LOG}" 2>&1 &
  EMU_PID=$!
  trap 'kill "${EMU_PID}" 2>/dev/null || true' EXIT
  wait_boot
  build_apk
  adb install -r target/android/folio/folio-universal.apk
  adb shell am force-stop app.folio
  snap home-cold
  # Place a tiny epub in app cache via push + run-as is hard; use file provider from sdcard.
  adb shell mkdir -p /sdcard/Download
  if [[ ! -f /tmp/sample.epub ]]; then
    curl -fsSL -o /tmp/sample.epub "https://www.gutenberg.org/ebooks/84.epub3.images" || \
      curl -fsSL -o /tmp/sample.epub "https://www.gutenberg.org/ebooks/84.epub.noimages"
  fi
  adb push /tmp/sample.epub /sdcard/Download/folio-test.epub
  adb shell am force-stop app.folio
  adb shell am start -a android.intent.action.VIEW -t application/epub+zip \
    -d "file:///sdcard/Download/folio-test.epub" -n app.folio/.FolioActivity || \
    adb shell am start -a android.intent.action.VIEW -t application/epub+zip \
    -d "file:///sdcard/Download/folio-test.epub"
  sleep 8
  snap l7-cold-open
  adb shell dumpsys window | grep -iE 'KEEP_SCREEN_ON|mCurrentFocus' | head -20 > "${OUT}/dumpsys-reading.txt" || true
  adb shell am force-stop app.folio
  adb shell mkdir -p /data/data/app.folio/cache
  adb shell "run-as app.folio sh -c 'echo reading > cache/folio_session'" 2>/dev/null || \
    adb shell "echo reading > /data/data/app.folio/cache/folio_session" 2>/dev/null || true
  adb shell monkey -p app.folio -c android.intent.category.LAUNCHER 1
  sleep 3
  snap home-after-stale-marker
  adb shell dumpsys window | grep -iE 'statusBars|navigationBars|mCurrentFocus' | head -20 > "${OUT}/dumpsys-home-stale.txt" || true
  echo "android-emulator-verify.sh: OK ($(date -Is))"
}

main "$@"