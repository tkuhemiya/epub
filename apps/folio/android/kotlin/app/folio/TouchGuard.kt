package app.folio

import android.view.MotionEvent

/**
 * Drops touches nobody meant (DoD I3): very short ones, a second finger, and a palm. The gesture
 * is cancelled, so the page hears that it ended without a tap. Rust ignores the very edges itself.
 *
 * Rune gap: its handlers don't see how long a touch lasted or how wide it was.
 */
class TouchGuard(private val pixelsPerInch: Float) {
    private var guarding = false
    private var dropped = false

    /** Passes on what should reach the page. [bare] is whether a touch could turn it. */
    fun pass(ev: MotionEvent, bare: Boolean, deliver: (MotionEvent) -> Boolean): Boolean {
        if (ev.actionMasked == MotionEvent.ACTION_DOWN) {
            guarding = bare
            dropped = false
        }
        if (!guarding) return deliver(ev)
        if (dropped) return true
        val brief =
            ev.actionMasked == MotionEvent.ACTION_UP && ev.eventTime - ev.downTime < SHORTEST_MS
        val palm = ev.touchMajor > PALM_INCHES * pixelsPerInch
        if (!brief && !palm && ev.pointerCount == 1) return deliver(ev)
        dropped = true
        if (ev.actionMasked == MotionEvent.ACTION_DOWN) return true
        val cancel = MotionEvent.obtain(ev)
        cancel.action = MotionEvent.ACTION_CANCEL
        deliver(cancel)
        cancel.recycle()
        return true
    }

    private companion object {
        const val SHORTEST_MS = 50L
        /** A thumb pressed flat is about 0.7 inches long; a palm's edge is well over an inch. */
        const val PALM_INCHES = 1.1f
    }
}
