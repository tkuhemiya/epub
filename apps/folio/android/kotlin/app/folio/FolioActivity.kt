package app.folio

import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import dev.rune.RuneActivity
import java.io.File
import java.util.concurrent.Executors

/**
 * Copies a `content://` EPUB into cache and forwards `file://` to Rust (DoD L7).
 * Hides system bars while reading (A1) and keeps the screen on for 10 minutes without a page turn (A5).
 *
 * Rune gap: `RuneActivity.dispatchViewIntent` forwards the VIEW URI as-is
 * (`crates/rune/android/src/main/java/dev/rune/RuneActivity.kt:375`). `content://` is
 * not a filesystem path, so this activity copies bytes once and sends a `file://` URL.
 *
 * Rune gap: a static page draws zero frames (DoD Q1), so Rust `view()` cannot expire
 * keep-awake. A Handler fires after [IDLE_MS]; the next page turn rewrites `folio_reading`
 * and this activity sets `FLAG_KEEP_SCREEN_ON` again.
 *
 * Chrome is re-read on resume, window focus, first frame, after an open, and ~100 ms after
 * a touch (so Rust has handled the event). No poll.
 */
class FolioActivity : RuneActivity() {
    private val main = Handler(Looper.getMainLooper())
    private val copies = Executors.newSingleThreadExecutor()
    private var reading = false
    private var barsHidden = false
    private var markerStamp = 0L

    private val chromeSoon = Runnable { applyChrome() }

    private val sleep =
        Runnable {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        // Before nativeInit: last-book-on-launch runs in init(), which needs a path even
        // when rune::android::cache_dir is still unset.
        runCatching {
            filesDir.mkdirs()
            File(filesDir, CACHE_HINT).writeText(cacheDir.absolutePath)
        }
        super.onCreate(savedInstanceState)
        // Assign before applyChrome: if the first frame already ran in super.onCreate,
        // Rune invokes this immediately so last-book-on-launch is not missed.
        runeView.onFirstFrame = { applyChrome() }
        applyCutout()
        applyChrome()
    }

    override fun onResume() {
        super.onResume()
        applyChrome()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            applyChrome()
        }
    }

    override fun onDestroy() {
        main.removeCallbacks(chromeSoon)
        main.removeCallbacks(sleep)
        copies.shutdownNow()
        super.onDestroy()
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        val handled = super.dispatchTouchEvent(ev)
        if (ev.actionMasked == MotionEvent.ACTION_UP) {
            scheduleChrome()
        }
        return handled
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
            val handled = super.dispatchViewIntent(intent)
            scheduleChrome()
            return handled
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
            scheduleChrome()
        }
    }

    private fun scheduleChrome() {
        main.removeCallbacks(chromeSoon)
        main.postDelayed(chromeSoon, AFTER_EVENT_MS)
    }

    private fun markerFile(): File {
        val cached = File(cacheDir, MARKER)
        val files = File(filesDir, MARKER)
        return when {
            cached.isFile && files.isFile ->
                if (cached.lastModified() >= files.lastModified()) cached else files
            cached.isFile -> cached
            else -> files
        }
    }

    private fun applyChrome() {
        val marker = markerFile()
        val readingNow = marker.isFile
        val body = runCatching { marker.readText() }.getOrDefault("")
        val awake = readingNow && body.trim() == "1"
        val stamp = if (readingNow) marker.lastModified() else 0L
        if (readingNow != reading) {
            reading = readingNow
            setBarsVisible(!reading)
            if (reading) {
                markerStamp = stamp
                if (awake) {
                    armKeepAwake()
                } else {
                    disarmKeepAwake()
                }
            } else {
                disarmKeepAwake()
                markerStamp = 0L
            }
        } else if (reading && !barsHidden) {
            setBarsVisible(false)
        }
        if (readingNow && stamp != markerStamp) {
            markerStamp = stamp
            if (awake) {
                armKeepAwake()
            } else {
                disarmKeepAwake()
            }
        }
    }

    private fun armKeepAwake() {
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        main.removeCallbacks(sleep)
        main.postDelayed(sleep, IDLE_MS)
    }

    private fun disarmKeepAwake() {
        main.removeCallbacks(sleep)
        window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    }

    private fun setBarsVisible(visible: Boolean) {
        if (!visible && !reading) return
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
        private const val MARKER = "folio_reading"
        private const val CACHE_HINT = "folio_cache_dir"
        private const val ERROR_UNREADABLE = "folio-error:unreadable"
        private const val IDLE_MS = 10L * 60L * 1000L
        private const val AFTER_EVENT_MS = 100L
    }
}
