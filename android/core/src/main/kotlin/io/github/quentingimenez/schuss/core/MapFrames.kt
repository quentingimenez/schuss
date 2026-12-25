package io.github.quentingimenez.schuss.core

/** The time between two frames that the app asks of a map whose view stays covered, in ms. */
const val FRAME_PERIOD_MS = 50L

/** The most frames that the app asks of a map once its style has loaded. */
const val FRAMES_AT_MOST = 40

/**
 * Whether the app asks the map for one more frame, when it has [asked] for that many since the
 * style loaded.
 */
@Suppress("UNUSED_PARAMETER")
fun asksForAFrame(
    loaded: Boolean,
    covered: Boolean,
    attached: Boolean,
    asked: Int,
): Boolean = false
