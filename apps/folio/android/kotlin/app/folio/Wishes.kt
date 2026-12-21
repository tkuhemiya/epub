package app.folio

import java.io.File

/**
 * What Rust wants of the phone, read from the `key=value` file it keeps in the cache folder
 * (`apps/folio/src/chrome.rs`, whose tests check that every key it writes is named here).
 */
data class Wishes(
    val reading: Boolean = false,
    /** Nothing over the page: stray touches are worth guarding against (DoD I3). */
    val bare: Boolean = false,
    val quiet: Boolean = false,
    val starred: Boolean = true,
    val alarms: Boolean = true,
    /** 0.0 to 1.0, or null to leave the backlight to the phone (DoD V7). */
    val backlight: Float? = null,
    val orientation: String = "free",
    val volumeKeys: Boolean = false,
    /** Milliseconds without a page turn before the screen may sleep (DoD A5). */
    val idle: Long = 0,
    val turns: Long = 0,
    /** A counter, a space, and the words to look up. */
    val lookup: String = "",
) {
    companion object {
        const val FILE = "folio_state"

        fun read(folder: File): Wishes {
            val text = runCatching { File(folder, FILE).readText() }.getOrNull() ?: return Wishes()
            val said =
                text.lineSequence()
                    .filter { '=' in it }
                    .associate { it.substringBefore('=') to it.substringAfter('=') }
            fun on(key: String) = said[key] == "1"
            return Wishes(
                reading = on("reading"),
                bare = on("bare"),
                quiet = on("quiet"),
                starred = on("starred"),
                alarms = on("alarms"),
                backlight = said["backlight"]?.toFloatOrNull(),
                orientation = said["orientation"] ?: "free",
                // Which way each key goes is Rust's business; here they are taken or left.
                volumeKeys = (said["volume"] ?: "off") != "off",
                idle = said["idle"]?.toLongOrNull() ?: 0,
                turns = said["turns"]?.toLongOrNull() ?: 0,
                lookup = said["lookup"].orEmpty(),
            )
        }
    }
}
