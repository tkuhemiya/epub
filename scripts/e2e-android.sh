#!/usr/bin/env bash
# Android emulator end-to-end for Folio on an S24-FE-sized AVD (when KVM is unavailable, slow).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

# shellcheck source=/dev/null
source /etc/profile.d/folio-android-sdk.sh

BOOK="${REPO_ROOT}/corpus/se-frankenstein.epub"
EVIDENCE="${REPO_ROOT}/docs/e2e/android"
AVD_NAME="folio-s24fe-e2e"
WORKDIR="$(mktemp -d)"
SERIAL="emulator-5554"

trap 'adb -s "${SERIAL}" emu kill 2>/dev/null || true; rm -rf "${WORKDIR}"' EXIT

mkdir -p "${EVIDENCE}"

if [[ ! -f "${BOOK}" ]]; then
  echo "e2e-android: missing ${BOOK}; run scripts/fetch-corpus.sh" >&2
  exit 1
fi

if [[ ! -e /dev/kvm ]]; then
  echo "e2e-android: /dev/kvm not available; trying TCG software emulation (slow)." >&2
  export ANDROID_I_WANT_MY_TCG=yes
  EMU_ACCEL_OPTS="-accel off"
else
  EMU_ACCEL_OPTS="-accel on"
fi

create_avd() {
  if avdmanager list avd | grep -q "Name: ${AVD_NAME}"; then
    return 0
  fi
  echo no | avdmanager create avd \
    -n "${AVD_NAME}" \
    -k "system-images;android-35;google_apis;x86_64" \
  --device "pixel_6" \
    --abi "google_apis/x86_64" 2>/dev/null || \
  echo no | avdmanager create avd \
    -n "${AVD_NAME}" \
    -k "system-images;android-35;google_apis;x86_64" \
    --abi "google_apis/x86_64"
  local cfg="${HOME}/.android/avd/${AVD_NAME}.avd/config.ini"
  if [[ -f "${cfg}" ]]; then
    sed -i \
      -e 's/^hw.lcd.width=.*/hw.lcd.width=1080/' \
      -e 's/^hw.lcd.height=.*/hw.lcd.height=2340/' \
      -e 's/^hw.lcd.density=.*/hw.lcd.density=420/' \
      "${cfg}" || true
    grep -q '^hw.lcd.width=' "${cfg}" || echo 'hw.lcd.width=1080' >>"${cfg}"
    grep -q '^hw.lcd.height=' "${cfg}" || echo 'hw.lcd.height=2340' >>"${cfg}"
    grep -q '^hw.lcd.density=' "${cfg}" || echo 'hw.lcd.density=420' >>"${cfg}"
  fi
}

boot_emulator() {
  if ! "${ANDROID_HOME}/emulator/emulator" -avd "${AVD_NAME}" ${EMU_ACCEL_OPTS} -no-audio -no-boot-anim \
    -gpu swiftshader_indirect -no-snapshot-save -no-metrics &>"${WORKDIR}/emulator.log" &
  then
    echo "e2e-android: emulator failed to start; see ${WORKDIR}/emulator.log" >&2
    exit 2
  fi
  local emu_pid=$!
  echo "${emu_pid}" >"${WORKDIR}/emu.pid"
  sleep 2
  if ! kill -0 "${emu_pid}" 2>/dev/null; then
    echo "e2e-android: emulator exited immediately (no KVM and TCG may be disabled)." >&2
    sed -n '1,40p' "${WORKDIR}/emulator.log" >&2 || true
    exit 2
  fi
  adb wait-for-device
  local waited=0
  until adb -s "${SERIAL}" shell getprop sys.boot_completed 2>/dev/null | grep -q 1; do
    sleep 2
    waited=$((waited + 2))
    if ((waited > 420)); then
      echo "e2e-android: emulator did not boot within ${waited}s (no KVM)" >&2
      kill "${emu_pid}" 2>/dev/null || true
      exit 2
    fi
  done
  adb -s "${SERIAL}" shell input keyevent 82 >/dev/null 2>&1 || true
}

shot() {
  local name="$1"
  adb -s "${SERIAL}" exec-out screencap -p >"${EVIDENCE}/android-${name}.png"
}

tap() {
  adb -s "${SERIAL}" shell input tap "$1" "$2"
}

launch_epub() {
  adb -s "${SERIAL}" shell am start -a android.intent.action.VIEW \
    -t application/epub+zip \
    -d "file:///data/user/0/app.folio/files/book.epub" \
    -n app.folio/dev.rune.RuneActivity >/dev/null
}

wait_stable() {
  sleep "$1"
}

# dp→px for 1080×2340 (scale ≈ 2.621).
FX=917
FY=2097
BX=210
BY=800
CX=540
CY=1169

create_avd
boot_emulator

echo "e2e-android: building APK…"
rune android build -p folio --abi x86_64
APK="${REPO_ROOT}/target/android/folio/folio-x86_64.apk"
if [[ ! -f "${APK}" ]]; then
  APK="$(find "${REPO_ROOT}/target/android" -name '*x86_64*.apk' | head -1)"
fi
adb -s "${SERIAL}" install -r "${APK}"

adb -s "${SERIAL}" push "${BOOK}" /data/local/tmp/book.epub
adb -s "${SERIAL}" shell run-as app.folio cp /data/local/tmp/book.epub files/book.epub

adb -s "${SERIAL}" logcat -c || true
START_MS="$(date +%s%3N)"
launch_epub
wait_stable 5
shot "first-page"
END_MS="$(date +%s%3N)"
COLD_MS=$((END_MS - START_MS))

tap "${FX}" "${FY}"
wait_stable 0.8
shot "page-forward"
HASH_FWD=$(sha256sum "${EVIDENCE}/android-first-page.png" "${EVIDENCE}/android-page-forward.png" | awk '{print $1}')

tap "${BX}" "${BY}"
wait_stable 0.8
shot "page-back"

tap "${CX}" "${CY}"
wait_stable 0.8
shot "menu"
# Dark theme chip (lower screen, third chip approximate).
tap 810 2050
wait_stable 0.8
shot "theme-dark"

adb -s "${SERIAL}" shell am force-stop app.folio
wait_stable 1
launch_epub
wait_stable 5
shot "relaunch"

# Rotation (DoD N3).
adb -s "${SERIAL}" shell settings put system accelerometer_rotation 0
adb -s "${SERIAL}" shell settings put system user_rotation 1
wait_stable 2
shot "landscape"
adb -s "${SERIAL}" shell settings put system user_rotation 0
wait_stable 2
shot "portrait-after-rotate"

adb -s "${SERIAL}" shell am force-stop app.folio
wait_stable 1
adb -s "${SERIAL}" shell monkey -p app.folio -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1 || true
wait_stable 3
shot "launcher"

CONTENT_URI="content://media/external/file/999/fake.epub"
adb -s "${SERIAL}" shell am force-stop app.folio
adb -s "${SERIAL}" shell am start -a android.intent.action.VIEW \
  -t application/epub+zip -d "${CONTENT_URI}" \
  -n app.folio/dev.rune.RuneActivity >/dev/null 2>&1 || true
wait_stable 3
shot "content-uri"

TURN_START=$(date +%s%3N)
tap "${FX}" "${FY}"
wait_stable 1
TURN_END=$(date +%s%3N)
TURN_MS=$((TURN_END - TURN_START))

python3 - "${EVIDENCE}" "${HASH_FWD}" "${COLD_MS}" "${TURN_MS}" <<'PY'
import hashlib
import sys
from pathlib import Path

evidence = Path(sys.argv[1])
errors: list[str] = []

needed = [
    "android-first-page.png",
    "android-page-forward.png",
    "android-page-back.png",
    "android-menu.png",
    "android-theme-dark.png",
    "android-relaunch.png",
    "android-portrait-after-rotate.png",
]
for name in needed:
    if not (evidence / name).is_file():
        errors.append(f"missing screenshot {name}")

def file_hash(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()

first = evidence / "android-first-page.png"
forward = evidence / "android-page-forward.png"
relaunch = evidence / "android-relaunch.png"
menu = evidence / "android-menu.png"
dark = evidence / "android-theme-dark.png"
rotate = evidence / "android-portrait-after-rotate.png"
back = evidence / "android-page-back.png"

if first.exists() and forward.exists() and file_hash(first) == file_hash(forward):
    errors.append("forward tap did not change the screen")

if relaunch.exists() and back.exists() and file_hash(relaunch) != file_hash(back):
    errors.append("N4: relaunch screen differs from post-back page (position not restored)")

if menu.exists() and dark.exists() and file_hash(menu) == file_hash(dark):
    errors.append("theme-dark tap did not change appearance")

if rotate.exists() and back.exists() and file_hash(rotate) != file_hash(back):
    errors.append("N3: portrait after rotate differs from before rotation")

cold_ms = int(sys.argv[3])
turn_ms = int(sys.argv[4])
(Path(evidence / "timing.txt")).write_text(
    f"cold_start_to_first_capture_ms={cold_ms}\npage_turn_sleep_ms={turn_ms}\n",
    encoding="utf-8",
)

if errors:
    print("e2e-android FAIL:", file=sys.stderr)
    for e in errors:
        print(f"  - {e}", file=sys.stderr)
    sys.exit(1)

print(f"e2e-android OK (cold≈{cold_ms}ms, turn window≈{turn_ms}ms)")
PY