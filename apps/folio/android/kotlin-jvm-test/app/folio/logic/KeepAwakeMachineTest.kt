package app.folio.logic

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class KeepAwakeMachineTest {
    @Test
    fun idleTimeout_clearsFlag_andAllowsRearmOnNextTouch() {
        var screenOn = false
        var idleTask: (() -> Unit)? = null
        val machine =
            KeepAwakeMachine(
                idleMs = 100,
                setKeepScreenOn = { screenOn = it },
                schedule = { _, task ->
                    idleTask = task
                    KeepAwakeMachine.CancelToken { idleTask = null }
                },
            )
        machine.arm()
        assertTrue(screenOn)
        idleTask!!.invoke()
        assertFalse(screenOn)
        assertFalse(machine.armed)
        machine.onTouchWhileReading()
        assertTrue(screenOn)
        assertTrue(machine.armed)
    }

}