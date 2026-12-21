package app.folio

import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.Choreographer
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import dev.rune.RuneActivity
import java.io.File
import java.io.IOException

/**
 * Folio activity: opens `content://` EPUBs into cache (DoD L7) and syncs immersive chrome from
 * Rust session state (DoD A1, A5).
 */
class FolioActivity : RuneActivity() {
    private val chromeSync =
        object : Choreographer.FrameCallback {
            override fun doFrame(frameTimeNanos: Long) {
                syncChrome()
                Choreographer.getInstance().postFrameCallback(this)
            }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Choreographer.getInstance().postFrameCallback(chromeSync)
    }

    override fun onDestroy() {
        Choreographer.getInstance().removeFrameCallback(chromeSync)
        super.onDestroy()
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
        return forwardContentEpub(uri, intent)
    }

    private fun forwardContentEpub(uri: Uri, intent: Intent): Boolean {
        return try {
            forwardContentEpubInner(uri, intent)
        } catch (_: kotlin.UninitializedPropertyAccessException) {
            false
        }
    }

    private fun forwardContentEpubInner(uri: Uri, intent: Intent): Boolean {
        try {
            val readPerm = Intent.FLAG_GRANT_READ_URI_PERMISSION
            if (intent.flags and readPerm != 0) {
                try {
                    contentResolver.takePersistableUriPermission(uri, readPerm)
                } catch (_: Throwable) {
                    // Non-persistable URIs are fine; we keep a private copy (DoD L7b).
                }
            }
            val dest = copyToIncomingCache(uri)
            val fileUri = Uri.fromFile(dest)
            return runeView.handleOpenUrl(fileUri.toString())
        } catch (t: Throwable) {
            val msg = t.message ?: t.javaClass.simpleName
            return runeView.handleOpenUrl("folio-error:${Uri.encode(msg)}")
        }
    }

    private fun copyToIncomingCache(uri: Uri): File {
        val dir = File(cacheDir, "incoming").apply { mkdirs() }
        val baseName =
            contentResolver.query(uri, arrayOf("_display_name"), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) else null
            }
        val safe =
            (baseName?.takeIf { it.endsWith(".epub", ignoreCase = true) } ?: "book.epub")
                .replace(Regex("""[^\w.\-]"""), "_")
        val dest = File(dir, safe)
        contentResolver.openInputStream(uri)?.use { input ->
            dest.outputStream().use { output -> input.copyTo(output) }
        } ?: throw IOException("Could not read $uri")
        return dest
    }

    private fun syncChrome() {
        val window = window ?: return
        val decor = window.decorView
        val reading = FolioChrome.readingSession(this)
        if (reading) {
            if (Build.VERSION.SDK_INT >= 30) {
                window.setDecorFitsSystemWindows(false)
                window.attributes.layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
                val controller = window.insetsController ?: decor.windowInsetsController
                val mask = WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars()
                controller?.hide(mask)
                controller?.systemBarsBehavior =
                    WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            } else {
                @Suppress("DEPRECATION")
                decor.systemUiVisibility =
                    View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                        View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                        View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or
                        View.SYSTEM_UI_FLAG_FULLSCREEN or
                        View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                        View.SYSTEM_UI_FLAG_IMMERSIVE
            }
            if (FolioChrome.keepAwake(this)) {
                window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            } else {
                window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            }
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            if (Build.VERSION.SDK_INT >= 30) {
                val controller = window.insetsController ?: decor.windowInsetsController
                val mask = WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars()
                controller?.show(mask)
            } else {
                @Suppress("DEPRECATION")
                decor.systemUiVisibility =
                    View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                        View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                        View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
            }
        }
    }
}