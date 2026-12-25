package io.github.quentingimenez.schuss

import android.graphics.Bitmap
import android.os.SystemClock
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.accessibility.enableAccessibilityChecks
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.tryPerformAccessibilityChecks
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.maplibre.android.maps.MapView

/**
 * The map of the app on a device, run once with the system light and once dark (the argument
 * `scheme`): MapLibre draws it, from the style of Givre in that scheme, with no network.
 */
@RunWith(AndroidJUnit4::class)
class MapTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    private val instrumentation = InstrumentationRegistry.getInstrumentation()

    private fun text(id: Int): String = compose.activity.getString(id)

    /** Waits for the map to load its style: the shell no longer says that it loads. */
    private fun ready() {
        val loading = text(R.string.map_loading)
        compose.waitUntil("the map has loaded", TIMEOUT) {
            compose.onAllNodesWithText(loading).fetchSemanticsNodes().isEmpty()
        }
    }

    /** How many pixels of the screen have [colour], of how many: (0, 0) without a screenshot. */
    private fun painted(colour: Int): Pair<Int, Int> {
        // The screen as the system composes it, the surface that OpenGL draws included.
        val shot = instrumentation.uiAutomation.takeScreenshot() ?: return 0 to 0
        val screen = shot.copy(Bitmap.Config.ARGB_8888, false)
        val pixels = IntArray(screen.width * screen.height)
        screen.getPixels(pixels, 0, screen.width, 0, 0, screen.width, screen.height)
        return pixels.count { it == colour } to pixels.size
    }

    @Test
    fun drawsTheMapOfGivreInTheSchemeOfTheSystemOnTheWholeScreen() {
        val base = givre(compose.activity).mapBase.toArgb()
        ready()
        val map = compose.onNodeWithTag(MAP).assertIsDisplayed().fetchSemanticsNode()
        assertEquals(compose.onRoot().fetchSemanticsNode().boundsInRoot, map.boundsInRoot)
        // MapLibre covers its view until it has drawn: a view still covered shows no map.
        compose.waitUntil("the view of the map is uncovered", TIMEOUT) {
            val root = compose.activity.window.decorView
            val view = compose.runOnUiThread<MapView?> { mapView(root) }
            view != null && view.foreground == null
        }
        // With its sources empty, the map is its background, the map base of the palette, on
        // most of the screen: the texts of the shell and the bars of the system cover the rest.
        val deadline = SystemClock.uptimeMillis() + TIMEOUT
        var screen = painted(base)
        while (2 * screen.first <= screen.second && SystemClock.uptimeMillis() < deadline) {
            SystemClock.sleep(100)
            screen = painted(base)
        }
        assertTrue(
            "the map paints ${screen.first} pixels of ${screen.second} in its base colour",
            2 * screen.first > screen.second,
        )
    }

    @Test
    fun passesTheChecksOfTheAccessibilityTestFrameworkOnceTheMapIsDrawn() {
        compose.enableAccessibilityChecks()
        ready()
        compose.onRoot().tryPerformAccessibilityChecks()
    }

    private companion object {
        /** How long the map may take to load its style and draw its first frame, in ms. */
        const val TIMEOUT = 10_000L
    }
}
