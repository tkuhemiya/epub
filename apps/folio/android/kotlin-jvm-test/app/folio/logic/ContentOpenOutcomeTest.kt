package app.folio.logic

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException

class ContentOpenOutcomeTest {
    @Test
    fun successfulCopy_yieldsFileUrl() {
        val path = "/data/cache/incoming.epub"
        val outcome = contentCopyOutcome({ /* ok */ }, path)
        assertTrue(outcome is ContentOpenOutcome.FileUrl)
        assertEquals("file://$path", contentOpenUrl(outcome))
    }

    @Test
    fun ioFailure_mapsToUnreadableErrorCode() {
        val outcome =
            contentCopyOutcome(
                { throw IOException("slow provider") },
                "/unused",
            )
        assertEquals(
            "folio-error:unreadable",
            contentOpenUrl(outcome),
        )
    }
}