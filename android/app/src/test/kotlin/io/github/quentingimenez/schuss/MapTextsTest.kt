package io.github.quentingimenez.schuss

import io.github.quentingimenez.schuss.core.MapState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The app gives core the text of strings/fr.json of each state of the map, in its place. */
class MapTextsTest {
    @Test
    fun eachStateOfTheMapHasItsTextOfTheContract() {
        assertEquals(R.string.map_loading, mapTexts.of(MapState.LOADING))
        assertEquals(R.string.map_failed, mapTexts.of(MapState.FAILED))
        assertNull(mapTexts.of(MapState.READY))
    }
}
