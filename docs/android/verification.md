# Android verification (L7, A1, A5)

## Automated (CI)

- `cargo xtask ci` — fmt, clippy, Rust tests, `scripts/test-kotlin.sh` (offline after setup), fence. **No network** during `ci`; Kotlin/JUnit jars are installed only by `bash scripts/setup-kotlin-test-deps.sh`.
- `rune android build -p folio --abi x86_64,arm64-v8a` — debug-signed APK (`android:debuggable="true"` in the manifest for emulator hooks).

**Kotlin/JVM setup (one-time, network):**

```sh
# Ubuntu (cloud): bundled in scripts/setup-cloud-env.sh
bash scripts/setup-kotlin-test-deps.sh

# macOS one-liner
brew install kotlin && bash scripts/setup-kotlin-test-deps.sh
```

**Offline CI check (after setup):**

```sh
HTTP_PROXY=127.0.0.1:9 HTTPS_PROXY=127.0.0.1:9 cargo xtask ci
```

## Emulator e2e (`scripts/android-emulator-verify.sh`)

Needs a **google_apis** system image (DocumentsUI). `aosp_atd` does not include `com.google.android.documentsui`.

Example AVD (software TCG on machines without KVM):

```sh
export ANDROID_I_WANT_MY_TCG=yes
source /etc/profile.d/folio-android-sdk.sh   # or local ANDROID_HOME
sdkmanager "system-images;android-35;google_apis;x86_64" emulator
echo no | avdmanager create avd -n folio_l7 -k "system-images;android-35;google_apis;x86_64" -d pixel_7 --force
emulator -avd folio_l7 -accel off -no-window -no-audio -no-boot-anim \
  -gpu swiftshader_indirect -memory 3072 -cores "$(nproc)" -no-snapshot
# wait: adb shell getprop sys.boot_completed = 1
bash scripts/android-emulator-verify.sh
```

Artifacts: `target/android-e2e/` (screenshots, dumpsys snippets, `bug1-result.txt`). The script:

1. Pushes `fixtures/android/test.epub` and `second.epub` to `/sdcard/Download/`.
2. Opens **Files** (`com.google.android.documentsui`), taps each EPUB (chooser → Folio → Just once).
3. Asserts on the `FolioActivity` block from `dumpsys window windows`: `fl=…KEEP_SCREEN_ON`, `type=statusBars … visible=false`, `type=navigationBars … visible=false` while reading; `visible=true` and no `KEEP_SCREEN_ON` on home after force-stop + launcher.
4. Clears keep-awake after idle using `run-as app.folio` + `cache/folio_debug_idle_ms` (requires debuggable APK).
5. Rebuilds at `${FOLIO_BUG1_COMMIT:-3c2c5e5}` in a git worktree and checks cold `content://` does **not** reach reading chrome, then rebuilds HEAD and passes.

**Component:** `app.folio/.FolioActivity`. Launcher-only: `adb shell monkey -p app.folio -c android.intent.category.LAUNCHER 1`.

Optional helper (not used by the script): `apps/folio/android/test-sender/` + `scripts/build-test-sender.sh` for grant-read VIEW without DocumentsUI.

## Galaxy S24 FE (hardware)

- Cold `content://` from Samsung My Files (same URI + `FLAG_GRANT_READ_URI_PERMISSION` as DocumentsUI).
- `adb exec-out screencap -p` while reading and on home.
- Inline `dumpsys window windows` lines next to each step (no committed `.txt` dumps in `docs/`).