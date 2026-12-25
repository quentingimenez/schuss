package io.github.quentingimenez.schuss

import android.content.Intent
import android.content.IntentFilter
import android.graphics.Bitmap
import android.os.PatternMatcher
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.TextView
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.accessibility.enableAccessibilityChecks
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.tryPerformAccessibilityChecks
import androidx.compose.ui.text.TextLayoutResult
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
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
    fun creditsTheSourcesOfTheMapByALineThatOpensTheirLicence() {
        ready()
        val credit = compose.onNodeWithText(text(R.string.map_attribution))
        credit.assertIsDisplayed().assertHasClickAction()
        val layouts = mutableListOf<TextLayoutResult>()
        credit.performSemanticsAction(SemanticsActions.GetTextLayoutResult) {
            assertTrue("the credit gives its layout", it(layouts))
        }
        // Wider than the screen it would wrap: it is never cut. Each of its characters is laid
        // out, which a line that ends with an ellipsis denies, and its lines keep their height.
        // Not hasVisualOverflow: to answer, Compose builds the layout again at the largest width
        // its place allowed, so a credit that fits on a line narrower than its place is said to
        // overflow its width (ParagraphLayoutCache.slowCreateTextLayoutResultOrNull and
        // TextLayoutResult.didOverflowWidth, read in the bytecode of Compose 1.13.1).
        val layout = layouts.single()
        val last = layout.lineCount - 1
        val whole = text(R.string.map_attribution).length
        val lines = "${layout.lineCount} line(s) of ${layout.multiParagraph.height} px"
        assertEquals("the characters of the credit laid out", whole, layout.getLineEnd(last, true))
        assertFalse("the credit is cut: $lines in ${layout.size}", layout.didOverflowHeight)
        // The licence is not opened: the monitor holds the intent that asks for it.
        val licence = IntentFilter(Intent.ACTION_VIEW)
        licence.addDataScheme("https")
        licence.addDataAuthority("www.openstreetmap.org", null)
        licence.addDataPath("/copyright", PatternMatcher.PATTERN_LITERAL)
        val opened = instrumentation.addMonitor(licence, null, true)
        try {
            credit.performClick()
            compose.waitForIdle()
            assertEquals("https://www.openstreetmap.org/copyright, opened", 1, opened.hits)
        } finally {
            instrumentation.removeMonitor(opened)
        }
    }

    @Test
    fun showsNoTextNorImageButItsOwn() {
        ready()
        val credit = text(R.string.map_attribution)
        val version = compose.activity.getString(R.string.app_version, argument("coreVersion"))
        val own = setOf(text(R.string.app_name), version, text(R.string.map_title), credit)
        // What the views say and draw, the map of MapLibre and its controls among them.
        val said = mutableListOf<String>()
        val images = mutableListOf<View>()
        compose.runOnUiThread {
            val views = mutableListOf(compose.activity.window.decorView)
            while (views.isNotEmpty()) {
                val view = views.removeAt(0)
                if (view.isShown) {
                    said += view.contentDescription?.toString().orEmpty()
                    said += (view as? TextView)?.text?.toString().orEmpty()
                    images += listOfNotNull(view as? ImageView)
                    val group = view as? ViewGroup
                    views += (0 until (group?.childCount ?: 0)).mapNotNull { group?.getChildAt(it) }
                }
            }
        }
        // What Compose says: the texts of the shell.
        val nodes = mutableListOf(compose.onRoot(useUnmergedTree = true).fetchSemanticsNode())
        while (nodes.isNotEmpty()) {
            val node: SemanticsNode = nodes.removeAt(0)
            val texts = node.config.getOrNull(SemanticsProperties.Text).orEmpty()
            said += texts.map { it.text }
            said += node.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty()
            nodes += node.children
        }
        val foreign = said.filter { it.isNotEmpty() && it !in own }
        assertEquals("texts from elsewhere than strings/fr.json", emptyList<String>(), foreign)
        assertEquals("the credit, once", 1, said.count { it == credit })
        // The logo of MapLibre and its attribution button are hidden: the shell credits the map.
        assertEquals("the images over the map", emptyList<View>(), images)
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
