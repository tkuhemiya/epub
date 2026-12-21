package app.folio.logic

import org.junit.Assert.assertEquals
import org.junit.Test

class ChromeBarsDecisionTest {
    @Test
    fun readingTurnsOn_hidesBarsOnce() {
        assertEquals(
            ChromeBarsAction.HIDE_IMMERSIVE,
            chromeBarsAction(reading = true, barsHidden = false),
        )
        assertEquals(
            ChromeBarsAction.NO_CHANGE,
            chromeBarsAction(reading = true, barsHidden = true),
        )
    }

    @Test
    fun home_showsBars() {
        assertEquals(
            ChromeBarsAction.SHOW_NORMAL,
            chromeBarsAction(reading = false, barsHidden = true),
        )
    }
}