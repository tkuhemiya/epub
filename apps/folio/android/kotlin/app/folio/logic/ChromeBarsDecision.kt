package app.folio.logic

/** Immersive system bars while reading (DoD A1). */
enum class ChromeBarsAction {
    HIDE_IMMERSIVE,
    SHOW_NORMAL,
    NO_CHANGE,
}

fun chromeBarsAction(reading: Boolean, barsHidden: Boolean): ChromeBarsAction =
    when {
        reading && !barsHidden -> ChromeBarsAction.HIDE_IMMERSIVE
        !reading && barsHidden -> ChromeBarsAction.SHOW_NORMAL
        else -> ChromeBarsAction.NO_CHANGE
    }
