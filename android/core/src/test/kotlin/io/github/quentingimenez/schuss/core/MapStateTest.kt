package io.github.quentingimenez.schuss.core

import io.kotest.property.Arb
import io.kotest.property.arbitrary.enum
import io.kotest.property.arbitrary.list
import io.kotest.property.checkAll
import kotlinx.coroutines.runBlocking
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertSame
import org.junit.jupiter.api.Test

class MapStateTest {
    @Test
    fun aMapStartsByLoadingItsStyle() {
        assertEquals(MapState.LOADING, MapState.initial())
        // The shell shows it at once, under the text that says it loads.
        val loading = Any()
        assertSame(loading, MapTexts(loading, Any()).of(MapState.initial()))
        assertEquals(true, MapState.initial().showsMap())
    }

    @Test
    fun aMapThatLoadsIsReadyOnceLoadedAndFailedOnceItFailed() {
        assertEquals(MapState.READY, MapState.LOADING.after(MapEvent.LOADED))
        assertEquals(MapState.FAILED, MapState.LOADING.after(MapEvent.FAILED))
    }

    @Test
    fun aReadyMapStaysReadyWithAnotherStyleAndFailsWhenItCannotLoadIt() {
        assertEquals(MapState.READY, MapState.READY.after(MapEvent.LOADED))
        assertEquals(MapState.FAILED, MapState.READY.after(MapEvent.FAILED))
    }

    @Test
    fun aFailedMapStaysFailedWhateverItSaysLater() {
        assertEquals(MapState.FAILED, MapState.FAILED.after(MapEvent.LOADED))
        assertEquals(MapState.FAILED, MapState.FAILED.after(MapEvent.FAILED))
    }

    @Test
    fun theMapFailedAsSoonAsItSaidSoAndIsReadyOnceItSaidAnythingElse() {
        runBlocking {
            checkAll(Arb.list(Arb.enum<MapEvent>(), 0..8)) { events ->
                val expected =
                    if (MapEvent.FAILED in events) {
                        MapState.FAILED
                    } else if (events.isEmpty()) {
                        MapState.LOADING
                    } else {
                        MapState.READY
                    }
                assertEquals(expected, events.fold(MapState.LOADING, MapState::after))
            }
        }
    }

    @Test
    fun theShellDrawsTheMapWhileItLoadsAndOnceReadyNeverOnceItFailed() {
        assertEquals(
            listOf(MapState.LOADING to true, MapState.READY to true, MapState.FAILED to false),
            MapState.entries.map { it to it.showsMap() },
        )
    }

    @Test
    fun aMapThatLoadsOrFailedHasItsTextAndAReadyMapHasNone() {
        // Two distinct objects: the text of another state is never the expected one.
        val loading = Any()
        val failed = Any()
        val texts = MapTexts(loading, failed)
        assertSame(loading, texts.of(MapState.LOADING))
        assertSame(failed, texts.of(MapState.FAILED))
        assertNull(texts.of(MapState.READY))
    }
}
