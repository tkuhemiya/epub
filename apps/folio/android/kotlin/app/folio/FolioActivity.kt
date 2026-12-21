package app.folio

import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.ActivityInfo
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.FileObserver
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import dev.rune.RuneActivity
import java.io.File
import java.util.TimeZone
import java.util.concurrent.Executors

/**
 * What an EPUB reader needs of Android that Rune doesn't do: copies a `content://` EPUB into the
 * cache and forwards `file://` to Rust (DoD L7), and carries out the [Wishes] Rust writes down.
 *
 * Rune gap: `RuneActivity.dispatchViewIntent` forwards the VIEW URI as-is
 * (`crates/rune/android/src/main/java/dev/rune/RuneActivity.kt:375`). `content://` is
 * not a filesystem path, so this activity copies bytes once and sends a `file://` URL.
 *
 * Rune gap: a static page draws zero frames (DoD Q1), so Rust `view()` cannot expire
 * keep-awake. A Handler fires after the idle time; the next page turn starts it again.
 *
 * Wishes are read again when the file changes, and on resume and the first frame. No poll.
 */
class FolioActivity : RuneActivity() {
    private val main = Handler(Looper.getMainLooper())
    private val copies = Executors.newSingleThreadExecutor()
    private var now = Wishes()
    private var barsHidden = false
    private var inFront = false
    private var askedForSilence = false
    private lateinit var silence: Silence
    private lateinit var guard: TouchGuard
    private lateinit var light: RoomLight
    private var watcher: FileObserver? = null

    private val read = Runnable { follow() }

    private val sleep =
        Runnable {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        silence = Silence(this)
        guard = TouchGuard(resources.displayMetrics.xdpi)
        light = RoomLight(this)
        // The app was killed while reading in silence: undo that before anything else (DoD A2).
        silence.end()
        // Wishes left by the last run say nothing about this one.
        File(cacheDir, Wishes.FILE).delete()
        runCatching { File(cacheDir, "folio_zone").writeText(TimeZone.getDefault().id) }
        super.onCreate(savedInstanceState)
        // If the first frame already ran in super.onCreate, Rune invokes this immediately, so
        // last-book-on-launch is not missed.
        runeView.onFirstFrame = { follow() }
        applyCutout()
        watch()
        follow()
    }

    override fun onResume() {
        super.onResume()
        inFront = true
        // Whatever moved the backlight, the bars or Do Not Disturb while away, start afresh.
        now = Wishes()
        barsHidden = false
        follow()
    }

    override fun onPause() {
        light.watch(false)
        super.onPause()
    }

    override fun onStop() {
        inFront = false
        silence.end()
        super.onStop()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus && now.reading) setBarsVisible(false)
    }

    override fun onDestroy() {
        watcher?.stopWatching()
        main.removeCallbacks(read)
        main.removeCallbacks(sleep)
        copies.shutdownNow()
        super.onDestroy()
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean =
        guard.pass(ev, now.bare) { super.dispatchTouchEvent(it) }

    /** DoD I2: the volume keys turn pages while a book is on screen, and only then. */
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val key =
            when (event.keyCode) {
                KeyEvent.KEYCODE_VOLUME_UP -> "volume-up"
                KeyEvent.KEYCODE_VOLUME_DOWN -> "volume-down"
                else -> null
            }
        if (key == null || !now.reading || !now.volumeKeys) return super.dispatchKeyEvent(event)
        // Held down, a key repeats; every fourth repeat is about five pages a second.
        if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount % 4 == 0) tell(key)
        return true
    }

    override fun dispatchViewIntent(intent: Intent?): Boolean {
        if (intent == null || intent.action != Intent.ACTION_VIEW) {
            return super.dispatchViewIntent(intent)
        }
        if ((intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) {
            return false
        }
        val uri = intent.data ?: return super.dispatchViewIntent(intent)
        if (!uri.scheme.equals("content", ignoreCase = true)) {
            return super.dispatchViewIntent(intent)
        }
        copies.execute { deliverCopy(uri) }
        return true
    }

    private fun deliverCopy(uri: Uri) {
        val dest = File(cacheDir, INCOMING)
        val url =
            try {
                dest.parentFile?.mkdirs()
                contentResolver.openInputStream(uri).use { input ->
                    if (input == null) {
                        throw java.io.IOException("no stream")
                    }
                    dest.outputStream().use { output -> input.copyTo(output) }
                }
                "file://${dest.absolutePath}"
            } catch (_: Exception) {
                ERROR_UNREADABLE
            }
        main.post {
            if (isFinishing || isDestroyed) return@post
            runeView.handleOpenUrl(url)
        }
    }

    private fun tell(what: String) {
        runeView.handleOpenUrl("folio:$what")
    }

    private fun watch() {
        // Rust renames a whole new file into place, which arrives as one event.
        val changed: (String?) -> Unit = { name ->
            if (name == Wishes.FILE) {
                main.removeCallbacks(read)
                main.post(read)
            }
        }
        watcher =
            if (Build.VERSION.SDK_INT >= 29) {
                object : FileObserver(cacheDir, MOVED_TO) {
                    override fun onEvent(event: Int, path: String?) = changed(path)
                }
            } else {
                @Suppress("DEPRECATION")
                object : FileObserver(cacheDir.path, MOVED_TO) {
                    override fun onEvent(event: Int, path: String?) = changed(path)
                }
            }
        watcher?.startWatching()
    }

    /** Carries out what changed since the last look. */
    private fun follow() {
        val was = now
        val want = Wishes.read(cacheDir)
        now = want
        if (want.reading != was.reading || (want.reading && !barsHidden)) {
            setBarsVisible(!want.reading)
        }
        if (want.reading != was.reading || want.turns != was.turns) {
            if (want.reading) keepAwake(want.idle) else maySleep()
        }
        if (inFront) light.watch(want.reading)
        if (want.backlight != was.backlight) setBacklight(want.backlight)
        if (want.orientation != was.orientation) setOrientation(want.orientation)
        if (inFront) keepQuiet(was, want)
        // The counter starts at 0; a new number is a new word.
        if (want.lookup != was.lookup && was.lookup.isNotEmpty() && !want.lookup.startsWith("0 ")) {
            lookUp(want.lookup.substringAfter(' '))
        }
    }

    private fun keepQuiet(was: Wishes, want: Wishes) {
        if (!want.quiet) {
            silence.end()
            askedForSilence = false
            return
        }
        if (silence.allowed) {
            val same = was.quiet && was.starred == want.starred && was.alarms == want.alarms
            if (!same) silence.begin(want.starred, want.alarms)
            return
        }
        if (askedForSilence) {
            // Back from the settings without the access: say so, and switch it off.
            askedForSilence = false
            tell("quiet-refused")
            return
        }
        askedForSilence = true
        try {
            startActivity(Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS))
        } catch (_: ActivityNotFoundException) {
            tell("quiet-refused")
        }
    }

    /** DoD V7. Zero would turn some screens off, so the lowest is a hundredth. */
    private fun setBacklight(level: Float?) {
        val attrs = window.attributes
        attrs.screenBrightness =
            level?.coerceIn(0.01f, 1f) ?: WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
        window.attributes = attrs
    }

    private fun setOrientation(name: String) {
        requestedOrientation =
            when (name) {
                "portrait" -> ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
                "landscape" -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                else -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
    }

    /** A dictionary if there is one, else whatever app offers to handle selected text. */
    private fun lookUp(words: String) {
        val define = Intent(Intent.ACTION_DEFINE).putExtra(Intent.EXTRA_TEXT, words)
        val process =
            Intent(Intent.ACTION_PROCESS_TEXT)
                .setType("text/plain")
                .putExtra(Intent.EXTRA_PROCESS_TEXT, words)
                .putExtra(Intent.EXTRA_PROCESS_TEXT_READONLY, true)
        for (intent in listOf(define, process)) {
            try {
                startActivity(intent)
                return
            } catch (_: ActivityNotFoundException) {
                continue
            }
        }
        tell("no-dictionary")
    }

    private fun keepAwake(idle: Long) {
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        main.removeCallbacks(sleep)
        main.postDelayed(sleep, idle)
    }

    private fun maySleep() {
        main.removeCallbacks(sleep)
        window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    }

    private fun setBarsVisible(visible: Boolean) {
        if (Build.VERSION.SDK_INT >= 30) {
            val controller = window.insetsController ?: window.decorView.windowInsetsController
            val mask = WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars()
            if (visible) {
                controller?.show(mask)
                barsHidden = false
            } else {
                controller?.hide(mask)
                controller?.systemBarsBehavior =
                    WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                barsHidden = true
            }
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility =
                if (visible) {
                    barsHidden = false
                    View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                        View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                        View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                } else {
                    barsHidden = true
                    View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                        View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                        View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or
                        View.SYSTEM_UI_FLAG_FULLSCREEN or
                        View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                        View.SYSTEM_UI_FLAG_IMMERSIVE
                }
        }
    }

    private fun applyCutout() {
        if (Build.VERSION.SDK_INT < 28) return
        val attrs = window.attributes
        attrs.layoutInDisplayCutoutMode =
            if (Build.VERSION.SDK_INT >= 30) {
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
            } else {
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        window.attributes = attrs
    }

    companion object {
        private const val INCOMING = "incoming.epub"
        private const val ERROR_UNREADABLE = "folio-error:unreadable"
    }
}
