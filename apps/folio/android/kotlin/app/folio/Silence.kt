package app.folio

import android.app.NotificationManager
import android.app.NotificationManager.Policy
import android.content.Context
import android.os.Build

/**
 * Do Not Disturb while reading (DoD A2), letting starred contacts and alarms through (A3).
 *
 * What was set before is written down first, so it can be put back when the book or the app is
 * left, or at the next launch if the app was killed in between.
 */
class Silence(context: Context) {
    private val manager = context.getSystemService(NotificationManager::class.java)
    private val saved = context.getSharedPreferences("silence", Context.MODE_PRIVATE)

    val allowed: Boolean
        get() = manager.isNotificationPolicyAccessGranted

    fun begin(starred: Boolean, alarms: Boolean) {
        if (!allowed) return
        if (!saved.contains(FILTER)) {
            // The reader already has their own Do Not Disturb on: leave it as it is.
            if (manager.currentInterruptionFilter != NotificationManager.INTERRUPTION_FILTER_ALL) return
            remember()
        }
        manager.notificationPolicy = policy(starred, alarms)
        manager.setInterruptionFilter(NotificationManager.INTERRUPTION_FILTER_PRIORITY)
    }

    /** Puts back what was there before [begin]. Does nothing when there is nothing to undo. */
    fun end() {
        if (!saved.contains(FILTER) || !allowed) return
        manager.notificationPolicy = before()
        // If it was switched off by hand while reading, that stands.
        if (manager.currentInterruptionFilter == NotificationManager.INTERRUPTION_FILTER_PRIORITY) {
            manager.setInterruptionFilter(saved.getInt(FILTER, NotificationManager.INTERRUPTION_FILTER_ALL))
        }
        saved.edit().clear().commit()
    }

    private fun remember() {
        val p = manager.notificationPolicy
        val edit =
            saved.edit()
                .putInt(FILTER, manager.currentInterruptionFilter)
                .putInt("categories", p.priorityCategories)
                .putInt("calls", p.priorityCallSenders)
                .putInt("messages", p.priorityMessageSenders)
        if (Build.VERSION.SDK_INT >= 28) edit.putInt("effects", p.suppressedVisualEffects)
        if (Build.VERSION.SDK_INT >= 30) edit.putInt("conversations", p.priorityConversationSenders)
        // Written before anything changes, and not left to happen later: a kill can come any time.
        edit.commit()
    }

    private fun before(): Policy {
        val categories = saved.getInt("categories", 0)
        val calls = saved.getInt("calls", Policy.PRIORITY_SENDERS_STARRED)
        val messages = saved.getInt("messages", Policy.PRIORITY_SENDERS_STARRED)
        val effects = saved.getInt("effects", 0)
        return when {
            Build.VERSION.SDK_INT >= 30 ->
                Policy(
                    categories,
                    calls,
                    messages,
                    effects,
                    saved.getInt("conversations", Policy.CONVERSATION_SENDERS_IMPORTANT),
                )
            Build.VERSION.SDK_INT >= 28 -> Policy(categories, calls, messages, effects)
            else -> Policy(categories, calls, messages)
        }
    }

    private fun policy(starred: Boolean, alarms: Boolean): Policy {
        var categories = 0
        if (starred) {
            categories = categories or Policy.PRIORITY_CATEGORY_CALLS or Policy.PRIORITY_CATEGORY_MESSAGES
        }
        if (Build.VERSION.SDK_INT >= 28) {
            // Music the reader put on keeps playing; only alarms are theirs to choose.
            categories = categories or Policy.PRIORITY_CATEGORY_MEDIA
            if (alarms) categories = categories or Policy.PRIORITY_CATEGORY_ALARMS
        }
        val from = Policy.PRIORITY_SENDERS_STARRED
        if (Build.VERSION.SDK_INT < 28) return Policy(categories, from, from)
        val hidden =
            Policy.SUPPRESSED_EFFECT_PEEK or
                Policy.SUPPRESSED_EFFECT_AMBIENT or
                Policy.SUPPRESSED_EFFECT_LIGHTS or
                Policy.SUPPRESSED_EFFECT_FULL_SCREEN_INTENT
        return Policy(categories, from, from, hidden)
    }

    private companion object {
        const val FILTER = "filter"
    }
}
