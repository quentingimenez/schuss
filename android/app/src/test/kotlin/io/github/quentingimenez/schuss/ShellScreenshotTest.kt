package io.github.quentingimenez.schuss

import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import io.github.quentingimenez.schuss.design.SchussPalette
import io.github.quentingimenez.schuss.design.SchussTokens
import org.junit.Rule
import org.junit.Test

/** The shell in each palette, against the screenshots of src/test/snapshots. */
class ShellScreenshotTest {
    @get:Rule
    val paparazzi = Paparazzi(deviceConfig = DeviceConfig.PIXEL_5)

    private fun snapshot(palette: SchussPalette) {
        paparazzi.snapshot {
            Shell(
                palette = palette,
                version = "0.0.0",
            )
        }
    }

    @Test
    fun givreLight() {
        snapshot(SchussTokens.givreLight)
    }

    @Test
    fun givreDark() {
        snapshot(SchussTokens.givreDark)
    }

    @Test
    fun poudreuseLight() {
        snapshot(SchussTokens.poudreuseLight)
    }

    @Test
    fun poudreuseDark() {
        snapshot(SchussTokens.poudreuseDark)
    }
}
