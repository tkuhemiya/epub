# Releasing Folio APKs

Releases are cut **only when you explicitly push a version tag** (`v*`) or trigger a manual dry run in GitHub Actions (**Actions → release → Run workflow**). Normal PRs and merges to `main` never publish a release.

## One-time setup: release signing keystore

Android only allows in-place upgrades (keeping your library, reading log, and saved pages) when every APK is signed by the **exact same keystore** and has a strictly higher `versionCode`.

1. Generate a permanent keystore on your computer (keep a secure backup outside git):
   ```sh
   keytool -genkeypair -v \
     -keystore folio-release.keystore \
     -alias folio \
     -keyalg RSA -keysize 4096 \
     -validity 10000
   ```
2. Add the 4 repository secrets (GitHub CLI or **Settings → Secrets and variables → Actions**):
   ```sh
   base64 -w 0 folio-release.keystore | gh secret set ANDROID_KEYSTORE_BASE64
   gh secret set ANDROID_STORE_PASS
   gh secret set ANDROID_KEY_ALIAS    # e.g. folio
   gh secret set ANDROID_KEY_PASS     # optional if same as store password
   ```

Never commit `folio-release.keystore` or any password.

## Cutting a release

1. Bump `android:versionCode` (strictly +1) and `android:versionName` (e.g. `0.1.0` → `0.2.0`) in [AndroidManifest.xml](../apps/folio/AndroidManifest.xml).
2. Commit and merge to `main` (ensuring `ci`, `host-perf`, and `corpus` are green).
3. Tag and push:
   ```sh
   git tag v0.2.0
   git push origin v0.2.0
   ```

The [release workflow](../.github/workflows/release.yml) then:
- Verifies the tag matches `v<versionName>` in `AndroidManifest.xml`.
- Runs `cargo xtask ci`.
- Builds a signed, compact `arm64-v8a` APK (`--release --compact --strip symbols`).
- Generates `SHA256SUMS.txt`.
- Uploads the unstripped `libfolio.so` as a 90-day workflow artifact (for native crash symbolication).
- Publishes `folio-v<version>-arm64-v8a.apk` and `SHA256SUMS.txt` on the GitHub Release with auto-generated notes.

*(Note: switching from an earlier debug-signed local APK to your new release-signed APK requires one `adb uninstall app.folio` first. Every release after that upgrades cleanly in place.)*
