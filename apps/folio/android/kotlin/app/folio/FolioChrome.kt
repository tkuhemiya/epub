package app.folio

import android.content.Context
import java.io.File

/** Reads the Rust-written reading marker (DoD A1). */
object FolioChrome {
    fun isReading(context: Context): Boolean {
        val file = File(context.cacheDir, "folio_session")
        return file.isFile && file.readText() == "reading"
    }
}