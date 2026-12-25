package io.github.quentingimenez.schuss

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import io.github.quentingimenez.schuss.core.MapState
import io.github.quentingimenez.schuss.design.SchussPalette
import io.github.quentingimenez.schuss.design.SchussTokens
import org.junit.Rule
import org.junit.Test

/**
 * The shell in each palette and each state of the map, against the screenshots of
 * src/test/snapshots: while the map loads, once it is ready with its credit, once it failed. And
 * with texts twice their size, when its credit is wider than the screen.
 */
class ShellScreenshotTest {
    @get:Rule
    val paparazzi = Paparazzi(deviceConfig = DeviceConfig.PIXEL_5)

    /**
     * Paparazzi cannot render the map of MapLibre, which OpenGL draws: the shell gets in its place
     * what the map draws while its sources are empty, the map base of the palette.
     */
    private fun snapshots(
        palette: SchussPalette,
        states: List<MapState> = MapState.entries,
    ) {
        for (state in states) {
            paparazzi.snapshot(name = state.name.lowercase()) {
                Shell(palette = palette, version = "0.0.0", state = state) {
                    Box(Modifier.fillMaxSize().background(palette.mapBase))
                }
            }
        }
    }

    @Test
    fun givreLight() {
        snapshots(SchussTokens.givreLight)
    }

    @Test
    fun givreLightWithLargeText() {
        // The credit wraps and is never cut (docs/decisions/0020-credit-de-la-carte.md).
        paparazzi.unsafeUpdateConfig(deviceConfig = DeviceConfig.PIXEL_5.copy(fontScale = 2f))
        snapshots(SchussTokens.givreLight, listOf(MapState.READY))
    }

    @Test
    fun givreDark() {
        snapshots(SchussTokens.givreDark)
    }

    @Test
    fun poudreuseLight() {
        snapshots(SchussTokens.poudreuseLight)
    }

    @Test
    fun poudreuseDark() {
        snapshots(SchussTokens.poudreuseDark)
    }
}
