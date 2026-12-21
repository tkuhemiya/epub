#!/usr/bin/env bash
# Build apps/folio/android/test-sender APK (emulator L7 helper; not part of Folio).
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ -f /etc/profile.d/folio-android-sdk.sh ]]; then
  # shellcheck source=/dev/null
  source /etc/profile.d/folio-android-sdk.sh
fi
: "${ANDROID_HOME:?ANDROID_HOME not set}"

bash scripts/build-fixture-epub.sh
ASSETS="apps/folio/android/test-sender/assets"
mkdir -p "${ASSETS}"
cp target/android-fixtures/test.epub "${ASSETS}/test.epub"

BUILD="target/android-test-sender"
rm -rf "${BUILD}"
mkdir -p "${BUILD}/classes"
SDK_PLATFORM="$(ls -d "${ANDROID_HOME}"/platforms/android-* 2>/dev/null | sort -V | tail -1)"
PLATFORM="${SDK_PLATFORM}/android.jar"
[[ -f "${PLATFORM}" ]] || {
  echo "build-test-sender: missing ${PLATFORM} (install an Android platform)" >&2
  exit 1
}
BT="$(ls -d "${ANDROID_HOME}"/build-tools/*/ 2>/dev/null | sort -V | tail -1)"
BT="${BT%/}"
[[ -x "${BT}/aapt" ]] || {
  echo "build-test-sender: no build-tools under ${ANDROID_HOME}" >&2
  exit 1
}

javac --release 8 -classpath "${PLATFORM}" \
  -d "${BUILD}/classes" \
  apps/folio/android/test-sender/src/app/folio/testsender/EpubProvider.java \
  apps/folio/android/test-sender/src/app/folio/testsender/SenderActivity.java

"${BT}/aapt" package -f \
  -M apps/folio/android/test-sender/AndroidManifest.xml \
  -A "${ASSETS}" \
  -I "${PLATFORM}" \
  -F "${BUILD}/unsigned.apk"

cd "${BUILD}/classes" && jar cf ../classes.jar . && cd - >/dev/null
mkdir -p "${BUILD}/dex-out"
"${BT}/d8" --lib "${PLATFORM}" --output "${BUILD}/dex-out" "${BUILD}/classes.jar"
(cd "${BUILD}/dex-out" && zip -q -u ../unsigned.apk classes.dex)

if [[ ! -f "${BUILD}/debug.keystore" ]]; then
  keytool -genkey -keystore "${BUILD}/debug.keystore" -storepass android -keypass android \
    -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Test" >/dev/null 2>&1
fi
"${BT}/zipalign" -f 4 "${BUILD}/unsigned.apk" "${BUILD}/aligned.apk"
"${BT}/apksigner" sign --min-sdk-version 26 --ks "${BUILD}/debug.keystore" \
  --ks-pass pass:android --key-pass pass:android --ks-key-alias androiddebugkey \
  "${BUILD}/aligned.apk"
cp "${BUILD}/aligned.apk" target/android-test-sender.apk
echo "build-test-sender: target/android-test-sender.apk"