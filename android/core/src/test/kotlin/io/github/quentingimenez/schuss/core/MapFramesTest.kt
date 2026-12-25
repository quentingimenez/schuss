package io.github.quentingimenez.schuss.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class MapFramesTest {
    private val again = listOf(FramesEvent.STYLE_LOADED, FramesEvent.ATTACHED, FramesEvent.STARTED)

    /** The frames of a map that has just become able to draw under a covered view. */
    private fun able(): MapFrames =
        again.fold(MapFrames.initial()) { frames, event -> frames.after(event, true) }

    /** [frames], then what it becomes each time its view, still covered, is woken: 100 times. */
    private fun woken(frames: MapFrames): List<MapFrames> =
        generateSequence(frames) { it.after(FramesEvent.WOKEN, true) }.take(100).toList()

    /** [frames] once its view, still covered, has been woken as often as it was asked to wait. */
    private fun spent(frames: MapFrames): MapFrames = woken(frames).first { it.wakeInMs == null }

    /** How many frames a map is asked for, from [frames] on, while its view stays covered. */
    private fun asked(frames: MapFrames): Int = woken(frames).takeWhile { it.wakeInMs != null }.size

    @Test
    fun aMapThatBecomesAbleToDrawUnderACoveredViewIsAskedForAFrameEvery50Ms() {
        assertEquals(50L, able().wakeInMs)
        assertEquals(50L, able().after(FramesEvent.WOKEN, true).wakeInMs)
    }

    @Test
    fun aMapIsAskedForItsFortiethFrameAndNotForAFortyFirst() {
        var frames = able()
        repeat(39) { frames = frames.after(FramesEvent.WOKEN, true) }
        assertEquals(50L, frames.wakeInMs)
        frames = frames.after(FramesEvent.WOKEN, true)
        assertEquals(null, frames.wakeInMs)
        assertEquals(null, frames.after(FramesEvent.WOKEN, true).wakeInMs)
        assertEquals(40, asked(able()))
    }

    @Test
    fun aMapIsAskedForNothingUntilItsStyleHasLoadedItsViewIsAttachedAndItsActivityHasStarted() {
        assertEquals(null, MapFrames.initial().wakeInMs)
        for (last in again) {
            var frames = MapFrames.initial()
            for (event in again - last) {
                frames = frames.after(event, true)
                assertEquals(null, frames.wakeInMs, "$event before $last")
            }
            assertEquals(null, frames.after(FramesEvent.WOKEN, true).wakeInMs, "woken before $last")
            assertEquals(50L, frames.after(last, true).wakeInMs, "$last, the last")
        }
    }

    @Test
    fun aMapWhoseViewIsUncoveredIsAskedForNoMoreEvenIfItIsCoveredAgain() {
        val uncovered = able().after(FramesEvent.WOKEN, false)
        assertEquals(null, uncovered.wakeInMs)
        assertEquals(null, uncovered.after(FramesEvent.WOKEN, true).wakeInMs)
    }

    @Test
    fun aMapWhoseActivityStopsIsAskedForNothingUntilItStartsAgainWithAllItsFrames() {
        // Stopped while its view waits, 39 frames still to ask for: woken, it asks for nothing.
        val stopped = able().after(FramesEvent.STOPPED, true).after(FramesEvent.WOKEN, true)
        assertEquals(null, stopped.wakeInMs)
        assertEquals(null, stopped.after(FramesEvent.ATTACHED, true).wakeInMs)
        assertEquals(null, stopped.after(FramesEvent.STYLE_LOADED, true).wakeInMs)
        val started = stopped.after(FramesEvent.STARTED, true)
        assertEquals(50L, started.wakeInMs)
        assertEquals(40, asked(started))
        // Stopped once all its frames are asked for: it has them all when it starts again.
        val back = spent(able()).after(FramesEvent.STOPPED, true).after(FramesEvent.STARTED, true)
        assertEquals(50L, back.wakeInMs)
        assertEquals(40, asked(back))
    }

    @Test
    fun aMapWhoseViewIsDetachedIsAskedForNothingUntilItIsAttachedAgainWithAllItsFrames() {
        // Detached while its view waits, 39 frames still to ask for: woken, it asks for nothing.
        val detached = able().after(FramesEvent.DETACHED, true).after(FramesEvent.WOKEN, true)
        assertEquals(null, detached.wakeInMs)
        assertEquals(null, detached.after(FramesEvent.STARTED, true).wakeInMs)
        assertEquals(null, detached.after(FramesEvent.STYLE_LOADED, true).wakeInMs)
        val attached = detached.after(FramesEvent.ATTACHED, true)
        assertEquals(50L, attached.wakeInMs)
        assertEquals(40, asked(attached))
        // Detached once all its frames are asked for: it has them all when it is attached again.
        val back = spent(able()).after(FramesEvent.DETACHED, true).after(FramesEvent.ATTACHED, true)
        assertEquals(50L, back.wakeInMs)
        assertEquals(40, asked(back))
    }

    @Test
    fun aMapWhoseStyleLoadsAgainIsAskedForAllItsFramesAgain() {
        val loaded = spent(able()).after(FramesEvent.STYLE_LOADED, true)
        assertEquals(50L, loaded.wakeInMs)
        assertEquals(40, asked(loaded))
    }

    @Test
    fun aViewThatWaitsAlreadyIsNotAskedToWaitTwice() {
        for (event in again) {
            // The map becomes able to draw again before its view is woken: one wait, not two.
            val waiting = able().after(FramesEvent.WOKEN, true).after(event, true)
            assertEquals(null, waiting.wakeInMs, "$event")
            val woken = waiting.after(FramesEvent.WOKEN, true)
            assertEquals(50L, woken.wakeInMs, "woken after $event")
            assertEquals(40, asked(woken), "$event")
        }
        // Stopped then started again, or detached then attached again, before it is woken.
        val gone = listOf(FramesEvent.STOPPED, FramesEvent.DETACHED)
        for ((gone, back) in gone.zip(listOf(FramesEvent.STARTED, FramesEvent.ATTACHED))) {
            val waiting = able().after(gone, true).after(back, true)
            assertEquals(null, waiting.wakeInMs, "$back after $gone")
            assertEquals(50L, waiting.after(FramesEvent.WOKEN, true).wakeInMs, "woken after $back")
        }
    }

    @Test
    fun aMapWhoseViewIsUncoveredIsAskedForNothingWhateverItsViewTells() {
        var frames = MapFrames.initial()
        // But that it releases its map, which ends its frames for good: the last test.
        for (event in again + FramesEvent.entries - FramesEvent.RELEASED + again) {
            frames = frames.after(event, false)
            assertEquals(null, frames.wakeInMs, "$event")
        }
        assertEquals(50L, frames.after(FramesEvent.STYLE_LOADED, true).wakeInMs)
    }

    @Test
    fun aMapThatIsReleasedIsAskedForNothingWhateverItsViewTellsNext() {
        val stopped = able().after(FramesEvent.STOPPED, true).after(FramesEvent.WOKEN, true)
        // Not released, each of these maps is asked for frames once it is able to draw again.
        val alive = listOf(MapFrames.initial(), able(), spent(able()), stopped)
        for (frames in alive) {
            val next = again + FramesEvent.WOKEN
            assertEquals(50L, next.fold(frames) { told, event -> told.after(event, true) }.wakeInMs)
        }
        for (frames in alive.map { it.after(FramesEvent.RELEASED, true) }) {
            assertEquals(null, frames.wakeInMs)
            for (event in FramesEvent.entries) {
                assertEquals(null, frames.after(event, true).wakeInMs, "$event")
                assertEquals(null, frames.after(event, false).wakeInMs, "$event, uncovered")
            }
            // All that makes a map able to draw, twice over, then a view that is woken.
            val next = again + again + FramesEvent.WOKEN + FramesEvent.WOKEN
            val told = next.runningFold(frames) { before, event -> before.after(event, true) }
            assertEquals(List(told.size) { null }, told.map { it.wakeInMs })
        }
    }
}
