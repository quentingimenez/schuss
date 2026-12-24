package io.github.quentingimenez.schuss.core

/** The states of the map, which the shell shows. */
enum class MapState {
    LOADING,
    READY,
    FAILED,
    ;

    companion object {
        /** The state of a map that has said nothing yet. */
        fun initial(): MapState = TODO("the state of a map that has said nothing yet")
    }
}

/** What the map says of the style it was given. */
enum class MapEvent {
    LOADED,
    FAILED,
}

/**
 * The state of the map once it has said [event]. A map that failed is gone: whatever it says
 * later, it stays failed.
 */
fun MapState.after(event: MapEvent): MapState {
    if (this == MapState.FAILED || event == MapEvent.FAILED) {
        return MapState.FAILED
    }
    return MapState.READY
}

/**
 * Whether the shell draws the map, with its credit: while it loads and once it is ready, never
 * once it failed, when its text takes its place.
 */
fun MapState.showsMap(): Boolean = this != MapState.FAILED

/**
 * The texts of the states of the map. [T] is the type of a text in the app (a string resource on
 * Android), which core does not know.
 */
class MapTexts<T>(
    private val loading: T,
    private val failed: T,
) {
    /** The text that the shell shows in [state], null when it shows the map alone. */
    fun of(state: MapState): T? {
        if (state == MapState.LOADING) {
            return loading
        }
        if (state == MapState.FAILED) {
            return failed
        }
        return null
    }
}
