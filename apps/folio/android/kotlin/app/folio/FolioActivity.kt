package app.folio

import android.content.Intent
import android.content.pm.ApplicationInfo
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.FileObserver
import android.os.Handler
import android.os.Looper
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import app.folio.logic.ChromeBarsAction
import app.folio.logic.ContentOpenOutcome
import app.folio.logic.FolioSession
import app.folio.logic.INCOMING_EPUB_FILE_NAME
import app.folio.logic.KeepAwakeMachine
import app.folio.logic.chromeBarsAction
import app.folio.logic.contentCopyOutcome
import app.folio.logic.contentOpenUrl
import dev.rune.RuneActivity
import java.io.File
import java.util.concurrent.Executors

/**
 * Folio activity: `content://` EPUB ingest (DoD L7), immersive bars (DoD A1), keep awake (DoD A5).
 */
class FolioActivity : RuneActivity() {
    private val mainHandler = Handler(Looper.getMainLooper())
    private val copyExecutor = Executors.newSingleThreadExecutor()
    private var sessionObserver: FileObserver? = null
    private var sessionReading = false
    private var barsHidden = false

    private lateinit var keepAwake: KeepAwakeMachine

    override fun onCreate(savedInstanceState: Bundle?) {
        keepAwake =
            KeepAwakeMachine(
                idleMs = keepAwakeIdleMs(),
                setKeepScreenOn = { on ->
                    if (on) {
                        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                    } else {
                        window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                    }
                },
                schedule = { delayMs, task ->
                    val runnable = Runnable { task() }
                    mainHandler.postDelayed(runnable, delayMs)
                    KeepAwakeMachine.CancelToken { mainHandler.removeCallbacks(runnable) }
                },
            )
        super.onCreate(savedInstanceState)
        applyDisplayCutoutOnce()
        startSessionObserver()
        applyChrome()
    }

    override fun onResume() {
        super.onResume()
        updateSessionReadingFromMarkerFile()
        applyChrome()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus && sessionReading) {
            setSystemBarsVisible(false)
        }
    }

    override fun onDestroy() {
        sessionObserver?.stopWatching()
        copyExecutor.shutdownNow()
        keepAwake.disarm()
        super.onDestroy()
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        if (ev.actionMasked == MotionEvent.ACTION_UP && sessionReading) {
            keepAwake.onTouchWhileReading()
            setSystemBarsVisible(false)
        }
        return super.dispatchTouchEvent(ev)
    }

    override fun dispatchViewIntent(intent: Intent?): Boolean {
        if (intent == null || intent.action != Intent.ACTION_VIEW) {
            return super.dispatchViewIntent(intent)
        }
        if ((intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) return false
        val uri = intent.data ?: return super.dispatchViewIntent(intent)
        if (!uri.scheme.equals("content", ignoreCase = true)) {
            return super.dispatchViewIntent(intent)
        }
        forwardContentEpubAsync(uri)
        return true
    }

    private fun forwardContentEpubAsync(uri: Uri) {
        copyExecutor.execute {
            val dest = incomingEpubFile()
            val outcome =
                contentCopyOutcome(
                    {
                        dest.parentFile?.mkdirs()
                        contentResolver.openInputStream(uri)?.use { input ->
                            dest.outputStream().use { output -> input.copyTo(output) }
                        } ?: throw java.io.IOException("no stream for $uri")
                    },
                    dest.absolutePath,
                )
            mainHandler.post { deliverOpenOutcome(outcome) }
        }
    }

    private fun deliverOpenOutcome(outcome: ContentOpenOutcome) {
        if (isFinishing || isDestroyed) return
        runeView.handleOpenUrl(contentOpenUrl(outcome))
    }

    private fun incomingEpubFile(): File = File(cacheDir, INCOMING_EPUB_FILE_NAME)

    private fun startSessionObserver() {
        sessionObserver?.stopWatching()
        val cache = cacheDir
        @Suppress("DEPRECATION")
        val mask: Int = FileObserver.DELETE or FileObserver.CLOSE_WRITE
        sessionObserver =
            if (Build.VERSION.SDK_INT >= 29) {
                object : FileObserver(cache, mask) {
                    override fun onEvent(event: Int, path: String?) {
                        onSessionMarkerEvent(path)
                    }
                }
            } else {
                @Suppress("DEPRECATION")
                object : FileObserver(cache.absolutePath, mask) {
                    override fun onEvent(event: Int, path: String?) {
                        onSessionMarkerEvent(path)
                    }
                }
            }
        sessionObserver?.startWatching()
    }

    private fun onSessionMarkerEvent(path: String?) {
        if (path != FolioSession.MARKER_FILE_NAME) return
        mainHandler.post {
            updateSessionReadingFromMarkerFile()
            applyChrome()
        }
    }

    private fun updateSessionReadingFromMarkerFile() {
        val marker = File(cacheDir, FolioSession.MARKER_FILE_NAME)
        val text = if (marker.isFile) marker.readText() else null
        sessionReading = FolioSession.isReadingMarker(text)
    }

    private fun applyChrome() {
        when (chromeBarsAction(sessionReading, barsHidden)) {
            ChromeBarsAction.HIDE_IMMERSIVE -> setSystemBarsVisible(false)
            ChromeBarsAction.SHOW_NORMAL -> setSystemBarsVisible(true)
            ChromeBarsAction.NO_CHANGE -> { }
        }
        if (sessionReading) {
            keepAwake.arm()
        } else {
            keepAwake.disarm()
        }
    }

    private fun setSystemBarsVisible(visible: Boolean) {
        if (!visible && !sessionReading) return
        val window = window ?: return
        if (Build.VERSION.SDK_INT >= 30) {
            val decor = window.decorView
            val controller = window.insetsController ?: decor.windowInsetsController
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
                    layoutLegacyFlags()
                } else {
                    barsHidden = true
                    immersiveLegacyFlags()
                }
        }
    }

    private fun applyDisplayCutoutOnce() {
        if (Build.VERSION.SDK_INT < 28) return
        val attrs = window.attributes
        attrs.layoutInDisplayCutoutMode =
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
        window.attributes = attrs
    }

    private fun keepAwakeIdleMs(): Long {
        if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0) {
            val raw =
                File(cacheDir, "folio_debug_idle_ms").takeIf { it.isFile }?.readText()?.trim()
            if (!raw.isNullOrEmpty()) {
                raw.toLongOrNull()?.takeIf { it > 0L }?.let { return it }
            }
        }
        return DEFAULT_KEEP_AWAKE_IDLE_MS
    }

    companion object {
        private const val DEFAULT_KEEP_AWAKE_IDLE_MS = 10L * 60L * 1000L

        @Suppress("DEPRECATION")
        private fun immersiveLegacyFlags(): Int =
            View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or
                View.SYSTEM_UI_FLAG_FULLSCREEN or
                View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                View.SYSTEM_UI_FLAG_IMMERSIVE

        @Suppress("DEPRECATION")
        private fun layoutLegacyFlags(): Int =
            View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
    }
}