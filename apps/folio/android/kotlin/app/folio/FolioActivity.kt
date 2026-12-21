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
import java.io.IOException
import java.util.concurrent.Executors

/**
 * Folio activity: `content://` EPUB ingest (DoD L7), immersive bars (DoD A1), keep awake (DoD A5).
 */
class FolioActivity : RuneActivity() {
    private val mainHandler = Handler(Looper.getMainLooper())
    private val copyExecutor = Executors.newSingleThreadExecutor()
    private var viewReady = false
    private var barsHidden = false
    private var keepAwakeArmed = false

    private val idleClearKeepAwake =
        Runnable {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        viewReady = true
        applyDisplayCutoutOnce()
        refreshChrome()
    }

    override fun onResume() {
        super.onResume()
        refreshChrome()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            refreshChrome()
        }
    }

    override fun onDestroy() {
        copyExecutor.shutdownNow()
        mainHandler.removeCallbacks(idleClearKeepAwake)
        super.onDestroy()
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        if (ev.actionMasked == MotionEvent.ACTION_UP && FolioChrome.isReading(this)) {
            resetKeepAwakeIdleTimer()
            refreshChrome()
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
        if (!viewReady) return false
        forwardContentEpubAsync(uri)
        return true
    }

    private fun forwardContentEpubAsync(uri: Uri) {
        copyExecutor.execute {
            val outcome =
                try {
                    copyIncomingEpub(uri)
                    Outcome.Url(Uri.fromFile(incomingEpubFile()).toString())
                } catch (_: IOException) {
                    Outcome.Error(ERROR_UNREADABLE)
                } catch (_: SecurityException) {
                    Outcome.Error(ERROR_UNREADABLE)
                }
            mainHandler.post { deliverOpenOutcome(outcome) }
        }
    }

    private fun deliverOpenOutcome(outcome: Outcome) {
        if (!viewReady) return
        when (outcome) {
            is Outcome.Url ->
                runeView.handleOpenUrl(outcome.url).also { refreshChrome() }
            is Outcome.Error ->
                runeView.handleOpenUrl("folio-error:${outcome.code}").also { refreshChrome() }
        }
    }

    private fun copyIncomingEpub(uri: Uri) {
        val dest = incomingEpubFile()
        dest.parentFile?.mkdirs()
        contentResolver.openInputStream(uri)?.use { input ->
            dest.outputStream().use { output -> input.copyTo(output) }
        } ?: throw IOException("no stream for $uri")
    }

    private fun incomingEpubFile(): File = File(cacheDir, INCOMING_EPUB_NAME)

    private fun refreshChrome() {
        val reading = FolioChrome.isReading(this)
        if (reading) {
            applyImmersiveBars()
            armKeepAwake()
        } else {
            showSystemBars()
            disarmKeepAwake()
        }
    }

    private fun applyDisplayCutoutOnce() {
        if (Build.VERSION.SDK_INT < 28) return
        val attrs = window.attributes
        attrs.layoutInDisplayCutoutMode =
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
        window.attributes = attrs
    }

    private fun applyImmersiveBars() {
        val window = window ?: return
        if (Build.VERSION.SDK_INT >= 30) {
            val decor = window.decorView
            val controller = window.insetsController ?: decor.windowInsetsController
            val mask = WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars()
            controller?.hide(mask)
            controller?.systemBarsBehavior =
                WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = immersiveLegacyFlags()
        }
        barsHidden = true
    }

    private fun showSystemBars() {
        if (!barsHidden) return
        val window = window ?: return
        if (Build.VERSION.SDK_INT >= 30) {
            val decor = window.decorView
            val controller = window.insetsController ?: decor.windowInsetsController
            val mask = WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars()
            controller?.show(mask)
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = layoutLegacyFlags()
        }
        barsHidden = false
    }

    private fun armKeepAwake() {
        if (!keepAwakeArmed) {
            window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            keepAwakeArmed = true
        }
        resetKeepAwakeIdleTimer()
    }

    private fun disarmKeepAwake() {
        mainHandler.removeCallbacks(idleClearKeepAwake)
        keepAwakeArmed = false
        window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    }

    private fun resetKeepAwakeIdleTimer() {
        if (!keepAwakeArmed) return
        mainHandler.removeCallbacks(idleClearKeepAwake)
        mainHandler.postDelayed(idleClearKeepAwake, KEEP_AWAKE_IDLE_MS)
    }

    private sealed class Outcome {
        data class Url(val url: String) : Outcome()

        data class Error(val code: String) : Outcome()
    }

    companion object {
        const val INCOMING_EPUB_NAME = "incoming.epub"
        const val ERROR_UNREADABLE = "unreadable"
        private const val KEEP_AWAKE_IDLE_MS = 10L * 60L * 1000L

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