package io.github.quentingimenez.schuss.core

/** The time that the view waits once it has asked its map for a frame, in ms. */
private const val FRAME_PERIOD_MS = 50L

/** The most frames that the view asks of its map each time the map becomes able to draw. */
private const val FRAMES_AT_MOST = 40

/**
 * What the view of the map tells of itself: the style of its map has loaded, it is attached to
 * its window or detached from it, its activity has started or stopped, the time that it was
 * asked to wait has passed, or it releases its map, which it tells before it destroys it.
 */
enum class FramesEvent {
    STYLE_LOADED,
    ATTACHED,
    DETACHED,
    STARTED,
    STOPPED,
    WOKEN,
    RELEASED,
}

/** What tells that the map becomes able to draw, or able again. */
private val ABLE_AGAIN = setOf(FramesEvent.STYLE_LOADED, FramesEvent.ATTACHED, FramesEvent.STARTED)

/**
 * The frames that the app asks of a map whose view stays covered. MapLibre covers its view until
 * the third frame that it finishes with its style loaded, asks for no frame after one that
 * failed, and draws none at rest: left alone, a map that lost a frame stays covered.
 *
 * A map is able to draw once its style has loaded, its view is attached and its activity has
 * started. Each time one of the three comes, or comes again, the view asks for a frame every
 * 50 ms while it is covered, 40 times at most. Once uncovered, or all its frames asked for, it
 * asks for no more until one of the three comes again: nothing else starts the frames again, so
 * they always end.
 *
 * A map that is released is asked for nothing more, whatever its view tells next: a map that is
 * destroyed stops the app when it is asked for a frame, and a wait may still end after that.
 *
 * The view says with each thing it tells whether MapLibre covers it, and no frame that
 * finishes is told: MapLibre uncovers its view from a listener of the frames that finish, so
 * the order of the listeners would decide what is read there, and the view that is woken reads
 * what a frame that failed leaves. MapLibre 13.8.1 never covers its view again: MapView sets
 * its foreground once, when it is made, and removes it once (MapView.java, lines 137 and 1671).
 * A view covered again is asked for no more all the same.
 *
 * It keeps its own word of the style: MapState does not tell a style that loads again.
 */
class MapFrames private constructor(
    private val loaded: Boolean,
    private val attached: Boolean,
    private val started: Boolean,
    /**
     * The frames asked for since the map became able to draw, 40 once no more is to ask. A style
     * that loads, a view that is attached and an activity that starts each put it back to 0, even
     * while the map is not able to draw yet: the last of the three to come makes it able.
     */
    private val asked: Int,
    private val waiting: Boolean,
    private val released: Boolean,
    /**
     * What the view does now. Null: nothing. Otherwise it asks its map for a frame, waits this
     * many ms, then tells [FramesEvent.WOKEN].
     *
     * What the view owes in return: each answer that is not null is followed by one
     * [FramesEvent.WOKEN], and only one, and the view never cancels its wait, not even when its
     * activity stops or when it is detached. The view that waits is asked for nothing until it
     * is woken: a wait that is cancelled would leave the map covered for good.
     */
    val wakeInMs: Long?,
) {
    /** The frames once the view has told [event], while MapLibre covers it or not. */
    fun after(
        event: FramesEvent,
        covered: Boolean,
    ): MapFrames {
        val loaded = loaded || event == FramesEvent.STYLE_LOADED
        val attached = event == FramesEvent.ATTACHED || (attached && event != FramesEvent.DETACHED)
        val started = event == FramesEvent.STARTED || (started && event != FramesEvent.STOPPED)
        val before = if (event in ABLE_AGAIN) 0 else asked
        // One wait at a time: a view that waits already asks when it is woken.
        val free = event == FramesEvent.WOKEN || !waiting
        val released = released || event == FramesEvent.RELEASED
        val able = loaded && attached && started && !released
        val asks = able && covered && free && before < FRAMES_AT_MOST
        // A view that is uncovered has all it needs: covered again, it is asked for no more.
        val now =
            when {
                !covered -> FRAMES_AT_MOST
                asks -> before + 1
                else -> before
            }
        val waits = asks || (waiting && event != FramesEvent.WOKEN)
        val wake = if (asks) FRAME_PERIOD_MS else null
        return MapFrames(loaded, attached, started, now, waits, released, wake)
    }

    companion object {
        /** The frames of a map that has told nothing yet. */
        fun initial(): MapFrames = MapFrames(false, false, false, 0, false, false, null)
    }
}
