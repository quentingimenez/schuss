package io.github.quentingimenez.schuss.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class MapFramesTest {
    /** Whether a map is asked for a frame, with everything that asks for one unless said. */
    private fun asks(
        loaded: Boolean = true,
        covered: Boolean = true,
        attached: Boolean = true,
        asked: Int = 0,
    ): Boolean = asksForAFrame(loaded, covered, attached, asked)

    @Test
    fun aMapWhoseStyleHasLoadedIsAskedForAFrameWhileItsViewIsCovered() {
        assertEquals(true, asks(asked = 0))
        assertEquals(true, asks(asked = 1))
    }

    @Test
    fun theFortiethFrameIsAskedForAndTheFortyFirstIsNot() {
        assertEquals(true, asks(asked = 39))
        assertEquals(false, asks(asked = 40))
        assertEquals(false, asks(asked = 41))
    }

    @Test
    fun aMapIsAskedForNothingOnceItsViewIsUncovered() {
        assertEquals(false, asks(covered = false, asked = 0))
        assertEquals(false, asks(covered = false, asked = 39))
    }

    @Test
    fun aMapIsAskedForNothingOnceItsViewIsDetached() {
        assertEquals(false, asks(attached = false, asked = 0))
        assertEquals(false, asks(attached = false, asked = 39))
    }

    @Test
    fun aMapIsAskedForNothingBeforeItsStyleHasLoaded() {
        assertEquals(false, asks(loaded = false, asked = 0))
        assertEquals(false, asks(loaded = false, asked = 39))
    }

    @Test
    fun aMapThatStaysCoveredIsAskedForFramesDuringTwoSeconds() {
        val asked = (0..100).count { asks(asked = it) }
        assertEquals(40, asked)
        assertEquals(2_000L, asked * FRAME_PERIOD_MS)
    }
}
