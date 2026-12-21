# Android verification (L7, A1, A5)

Cursor Cloud has **no `/dev/kvm`**, so emulator runs are not executed in CI here.

## Galaxy S24 FE (or any device with adb)

```sh
source /etc/profile.d/folio-android-sdk.sh
rune android build -p folio --abi arm64-v8a
adb install -r target/android/folio/folio-universal.apk
adb shell am start -n app.folio/.FolioActivity
# Or launch by package (resolves launcher activity):
adb shell monkey -p app.folio -c android.intent.category.LAUNCHER 1
adb push book.epub /sdcard/Download/
adb shell am start -a android.intent.action.VIEW -t application/epub+zip -d "content://…"
adb exec-out screencap -p > l7-reading.png
adb shell dumpsys window | grep -iE 'KEEP_SCREEN_ON|statusBars|navigationBars'
```

**PR #4 scripts:** use `app.folio/.FolioActivity` (not `dev.rune.RuneActivity`). Prefer `adb shell am start -n app.folio/.FolioActivity` or package-only launch.