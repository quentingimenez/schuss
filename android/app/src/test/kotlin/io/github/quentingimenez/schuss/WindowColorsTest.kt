package io.github.quentingimenez.schuss

import androidx.compose.ui.graphics.toArgb
import io.github.quentingimenez.schuss.design.SchussTokens
import org.junit.Assert.assertEquals
import org.junit.Test
import org.w3c.dom.Element
import java.io.File

/**
 * Before the first frame of Compose, the system draws the window, and from Android 12 the splash
 * screen: both take the background of Givre in the scheme of the system, which the build writes
 * from design/dist/SchussTokens.kt, never the background of the Material theme of the system.
 */
class WindowColorsTest {
    /** The colour `window_background` of the generated [file], as an ARGB integer. */
    private fun windowBackground(file: File): Int {
        val color = elements(xml(file), "color").single()
        assertEquals("window_background", color.getAttribute("name"))
        val value = color.textContent
        assertEquals("$value is #AARRGGBB", 9, value.length)
        return value.removePrefix("#").toLong(16).toInt()
    }

    /** The items of the style `Theme.Schuss` in the resource directory [values]. */
    private fun theme(values: String): Map<String, String> {
        val file = File(built("schuss.resources"), "$values/themes.xml")
        val styles = elements(xml(file), "style")
        val style = styles.single { it.getAttribute("name") == "Theme.Schuss" }
        val items = style.getElementsByTagName("item")
        return (0 until items.length).associate {
            val item = items.item(it) as Element
            item.getAttribute("name") to item.textContent.trim()
        }
    }

    @Test
    fun theWindowOfEachSchemeHasTheBackgroundOfGivre() {
        val colors = built("schuss.windowColors")
        assertEquals(
            SchussTokens.givreLight.bg.toArgb(),
            windowBackground(File(colors, "values/colors.xml")),
        )
        assertEquals(
            SchussTokens.givreDark.bg.toArgb(),
            windowBackground(File(colors, "values-night/colors.xml")),
        )
    }

    @Test
    fun theThemePaintsTheWindowAndFromAndroid12TheSplashWithIt() {
        assertEquals(
            mapOf("android:windowBackground" to "@color/window_background"),
            theme("values"),
        )
        assertEquals(
            mapOf(
                "android:windowBackground" to "@color/window_background",
                "android:windowSplashScreenBackground" to "@color/window_background",
            ),
            theme("values-v31"),
        )
    }
}
