package app.folio.logic

import java.io.IOException

/** Result of copying a `content://` EPUB into app cache (DoD L7). */
sealed class ContentOpenOutcome {
    data class FileUrl(val url: String) : ContentOpenOutcome()

    data class ErrorCode(val code: String) : ContentOpenOutcome()
}

/** Must match [app.folio.FolioActivity.INCOMING_EPUB_NAME] and Rust `open::INCOMING_EPUB_NAME`. */
const val INCOMING_EPUB_FILE_NAME: String = "incoming.epub"

const val ERROR_UNREADABLE_CODE: String = "unreadable"

fun contentCopyOutcome(copy: () -> Unit, destPath: String): ContentOpenOutcome =
    try {
        copy()
        ContentOpenOutcome.FileUrl("file://$destPath")
    } catch (_: IOException) {
        ContentOpenOutcome.ErrorCode(ERROR_UNREADABLE_CODE)
    } catch (_: SecurityException) {
        ContentOpenOutcome.ErrorCode(ERROR_UNREADABLE_CODE)
    }

fun contentOpenUrl(outcome: ContentOpenOutcome): String =
    when (outcome) {
        is ContentOpenOutcome.FileUrl -> outcome.url
        is ContentOpenOutcome.ErrorCode -> "folio-error:${outcome.code}"
    }
