package app.folio.logic

import org.junit.Assert.assertEquals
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

    @Test
    fun touchBeforeTimeout_cancelsPendingTimer() {
        var cancelCount = 0
        var scheduleCount = 0
        val machine =
            KeepAwakeMachine(
                idleMs = 10_000,
                setKeepScreenOn = { },
                schedule = { _, _ ->
                    scheduleCount++
                    KeepAwakeMachine.CancelToken { cancelCount++ }
                },
            )
        machine.arm()
        assertEquals(1, scheduleCount)
        machine.onTouchWhileReading()
        assertEquals(1, cancelCount)
        assertEquals(2, scheduleCount)
    }

    @Test
    fun disarm_cancelsPendingTimer() {
        var cancelCount = 0
        val machine =
            KeepAwakeMachine(
                idleMs = 10_000,
                setKeepScreenOn = { },
                schedule = { _, _ ->
                    KeepAwakeMachine.CancelToken { cancelCount++ }
                },
            )
        machine.arm()
        machine.disarm()
        assertEquals(1, cancelCount)
        assertFalse(machine.armed)
    }

    @Test
    fun armWhileArmed_doesNotStackTimers() {
        var cancelCount = 0
        var scheduleCount = 0
        val machine =
            KeepAwakeMachine(
                idleMs = 10_000,
                setKeepScreenOn = { },
                schedule = { _, _ ->
                    scheduleCount++
                    KeepAwakeMachine.CancelToken { cancelCount++ }
                },
            )
        machine.arm()
        machine.arm()
        assertEquals(1, cancelCount)
        assertEquals(2, scheduleCount)
    }
}