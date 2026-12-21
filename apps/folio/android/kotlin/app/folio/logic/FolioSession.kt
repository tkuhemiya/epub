package app.folio.logic

/** Contents of `cacheDir/folio_session`; must match Rust `chrome.rs` marker. */
object FolioSession {
    const val MARKER_FILE_NAME: String = "folio_session"
    const val READING_TEXT: String = "reading"

    fun isReadingMarker(fileText: String?): Boolean = fileText == READING_TEXT
}
