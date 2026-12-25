package io.github.quentingimenez.schuss.core

/** The time between two frames that the app asks of a map whose view stays covered, in ms. */
const val FRAME_PERIOD_MS = 50L

/** The most frames that the app asks of a map once its style has loaded. */
const val FRAMES_AT_MOST = 40

/**
 * Whether the app asks the map for one more frame, when it has [asked] for that many since the
 * style loaded. MapLibre covers its view until it has finished three frames of a loaded style,
 * asks for no frame after one that failed, and draws none at rest: the app asks while the style
 * is [loaded] and the view still [covered] and [attached] to its window, [FRAMES_AT_MOST] times
 * at most.
 */
fun asksForAFrame(
    loaded: Boolean,
    covered: Boolean,
    attached: Boolean,
    asked: Int,
): Boolean = loaded && covered && attached && asked < FRAMES_AT_MOST
