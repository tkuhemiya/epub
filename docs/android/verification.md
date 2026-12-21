# Android verification (L7, A1, A5)

## Automated (CI)

- `cargo xtask ci` (includes `scripts/test-kotlin.sh`)
- `rune android build -p folio --abi x86_64,arm64-v8a`

## Emulator without KVM (cloud VM)

ATD image + software TCG:

```sh
export ANDROID_I_WANT_MY_TCG=yes
source /etc/profile.d/folio-android-sdk.sh
yes | sdkmanager --licenses
sdkmanager "system-images;android-30;aosp_atd;x86_64" emulator
echo no | avdmanager create avd -n folio_atd30 -k "system-images;android-30;aosp_atd;x86_64" -d pixel_4 --force
emulator -avd folio_atd30 -accel off -no-window -no-audio -no-boot-anim \
  -gpu swiftshader_indirect -memory 3072 -cores "$(nproc)" -no-snapshot
# Boot ~3–15 min on TCG; wait for: adb shell getprop sys.boot_completed = 1
```

Or: `bash scripts/android-emulator-verify.sh` (same flags; log in `docs/android/emulator.log`).

**Component:** `app.folio/.FolioActivity` (not `dev.rune.RuneActivity`). Package-only: `adb shell monkey -p app.folio -c android.intent.category.LAUNCHER 1`.

**Keep-awake idle on device tests:** write `echo 3000 > folio_debug_idle_ms` under app `cache/` (debug builds) or use `FolioActivity.debugKeepAwakeIdleMsOverride` in JVM tests.

**Note:** `adb shell am start … content://… -f 1` cannot grant URI rights from the shell; use My Files on hardware, or `file://` VIEW on emulator only to exercise the intent → Rust path.

## Galaxy S24 FE (hardware still required)

- Cold `content://` from Samsung My Files after `adb shell am force-stop app.folio`
- `adb exec-out screencap -p` while reading (immersive) and on home (bars visible)
- `adb shell dumpsys window | grep -iE 'KEEP_SCREEN_ON|statusBars'`
- Force-stop while reading, launcher start → home not immersive (stale `folio_session` cleared in Rust `init`)