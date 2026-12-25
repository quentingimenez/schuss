package io.github.quentingimenez.schuss.core

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class MapMemoryTest {
    private fun freed(levels: List<Int>): List<Int> = levels.filter { freesMapMemory(it) }

    @Test
    fun theMapFreesItsMemoryWhenTheSystemRunsLowWhileTheAppIsUsed() {
        // TRIM_MEMORY_RUNNING_LOW and TRIM_MEMORY_RUNNING_CRITICAL.
        assertEquals(listOf(10, 15), freed(listOf(10, 15)))
    }

    @Test
    fun theMapFreesItsMemoryFromTheLevelOfAnAppInTheBackgroundOn() {
        // TRIM_MEMORY_BACKGROUND, TRIM_MEMORY_MODERATE and TRIM_MEMORY_COMPLETE, and between.
        assertEquals(listOf(40, 41, 60, 80, 81), freed(listOf(39, 40, 41, 60, 80, 81)))
    }

    @Test
    fun theMapKeepsItsMemoryWhenNothingLacksOrWhenTheAppOnlyLeavesTheScreen() {
        // TRIM_MEMORY_RUNNING_MODERATE (5) and TRIM_MEMORY_UI_HIDDEN (20): on a chairlift the
        // app leaves the screen and comes back all the time, and its map must not load again.
        assertEquals(emptyList<Int>(), freed(listOf(-1, 0, 4, 5, 6, 9, 11, 14, 16, 19, 20, 21, 39)))
    }
}
