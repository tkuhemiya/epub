# Android verification (L7, A1, A5)

This branch adds `app.folio.FolioActivity` (Kotlin) plus Rust open/chrome wiring.

## Emulator on Cursor Cloud

This environment has **no `/dev/kvm`**. The Android emulator refuses to start unless a hardware CPU accelerator is available (`Software CPU emulation (-accel off) is not supported`). Full DoD L7 / A1 / A5 checks on an x86_64 emulator were **not run here**.

On a machine with KVM (or a physical Galaxy S24 FE):

```sh
source /etc/profile.d/folio-android-sdk.sh
rune android build -p folio --abi x86_64
adb install -r target/android/folio/folio-universal.apk
adb push /path/to/book.epub /sdcard/Download/
# Open from Files, or:
adb shell am start -a android.intent.action.VIEW -t application/epub+zip -d content://...
adb exec-out screencap -p > docs/android/l7-reading.png
adb shell dumpsys window | grep -iE 'KEEP_SCREEN_ON|statusBars|navigationBars'
```

## Automated checks run in CI (desktop)

- `apps/folio/src/open.rs` — URI and error decoding (`// DoD L7`)
- `apps/folio/src/chrome.rs` — idle timer and reading session (`// DoD A5`, `// DoD A1`)
- `cargo xtask ci` (includes manifest L9 / L7 intent tests)

## APK build

Universal debug APK builds for **x86_64** and **arm64-v8a**:

```sh
rune android build -p folio --abi x86_64,arm64-v8a
# -> target/android/folio/folio-universal.apk
```