package app.folio

import android.content.Context
import java.io.File

/** Reads Rust-written session files for immersive chrome (DoD A1, A5). */
object FolioChrome {
    private const val IDLE_MS: Long = 10 * 60 * 1000

    fun readingSession(context: Context): Boolean {
        val file = File(context.cacheDir, "folio_session")
        return file.isFile && file.readText() == "reading"
    }

    fun keepAwake(context: Context): Boolean {
        if (!readingSession(context)) return false
        val turn = File(context.cacheDir, "folio_last_turn_ms")
        if (!turn.isFile) return true
        val last =
            turn.readText().trim().toLongOrNull() ?: return true
        return System.currentTimeMillis() - last < IDLE_MS
    }
}