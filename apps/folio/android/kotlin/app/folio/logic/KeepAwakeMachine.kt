package app.folio.logic

/** Keep-screen-on with an idle timeout (DoD A5). Clock and scheduling are injected for JVM tests. */
class KeepAwakeMachine(
    private val idleMs: Long,
    private val setKeepScreenOn: (Boolean) -> Unit,
    private val schedule: (delayMs: Long, task: () -> Unit) -> CancelToken,
) {
    var armed: Boolean = false
        private set

    private var idleToken: CancelToken? = null

    fun arm() {
        if (!armed) {
            armed = true
            setKeepScreenOn(true)
        }
        resetIdleTimer()
    }

    fun disarm() {
        armed = false
        idleToken?.cancel()
        idleToken = null
        setKeepScreenOn(false)
    }

    /** Call on reader touch while the session is still reading. */
    fun onTouchWhileReading() {
        if (!armed) {
            arm()
            return
        }
        resetIdleTimer()
    }

    private fun resetIdleTimer() {
        idleToken?.cancel()
        idleToken =
            schedule(idleMs) {
                armed = false
                setKeepScreenOn(false)
            }
    }

    fun interface CancelToken {
        fun cancel()
    }
}
