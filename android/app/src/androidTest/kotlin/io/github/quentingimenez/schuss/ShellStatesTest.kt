package io.github.quentingimenez.schuss

import android.content.ActivityNotFoundException
import android.content.ContextWrapper
import android.content.Intent
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.AndroidUriHandler
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.accessibility.enableAccessibilityChecks
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.tryPerformAccessibilityChecks
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.quentingimenez.schuss.core.LICENCE
import io.github.quentingimenez.schuss.core.MapState
import io.github.quentingimenez.schuss.design.SchussPalette
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The shell in each state of the map, on a device, in Givre in the scheme of the system. A box
 * stands for the map of MapLibre, which says its state when it pleases: the shell is given the
 * state, and draws the box where it draws the map.
 */
@RunWith(AndroidJUnit4::class)
class ShellStatesTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    private val stand = "stand-in for the map"

    /**
     * Bars of the system that a test gives the shell: the emulators of the CI have none at the
     * bottom of the screen nor on its sides, where the credit is.
     */
    private val bars = WindowInsets(left = 0.dp, top = 24.dp, right = 16.dp, bottom = 48.dp)

    /** Where the stand-in for the map was tapped. */
    private val tapsOnTheMap = mutableListOf<Offset>()

    private fun text(id: Int): String = compose.activity.getString(id)

    /**
     * Shows the shell in [state] in place of the one of the activity; returns its palette. Its
     * credit opens the licence with [links], those of the system when null. Its texts are
     * [fontScale] times their size, the setting of a reader who asks for larger text. It keeps
     * clear of [insets], those of the window when null.
     */
    private fun show(
        state: MapState,
        links: UriHandler? = null,
        fontScale: Float = 1f,
        insets: WindowInsets? = null,
    ): SchussPalette {
        val palette = givre(compose.activity)
        compose.enableAccessibilityChecks()
        compose.runOnUiThread {
            compose.activity.setContent {
                val opening = links ?: LocalUriHandler.current
                val density = Density(LocalDensity.current.density, fontScale)
                CompositionLocalProvider(
                    LocalUriHandler provides opening,
                    LocalDensity provides density,
                ) {
                    Shell(
                        palette = palette,
                        version = "0.0.0",
                        state = state,
                        insets = insets ?: WindowInsets.safeDrawing,
                    ) {
                        Box(
                            Modifier
                                .fillMaxSize()
                                .background(palette.mapBase)
                                .testTag(stand)
                                .pointerInput(Unit) { detectTapGestures { tapsOnTheMap += it } },
                        )
                    }
                }
            }
        }
        compose.waitForIdle()
        return palette
    }

    /** A handler of links on a phone where no app opens one, and the addresses it was [asked]. */
    private fun noApp(asked: MutableList<String?>): UriHandler {
        // What Android answers when no app opens an address (Context.startActivity), given to
        // the handler of Compose itself.
        val phone =
            object : ContextWrapper(compose.activity) {
                override fun startActivity(intent: Intent) {
                    asked += "${intent.action} ${intent.dataString}"
                    throw ActivityNotFoundException("no app opens ${intent.dataString}")
                }
            }
        return AndroidUriHandler(phone)
    }

    /** Where the credit is drawn and answers a tap, in the root. */
    private fun credit(): Rect =
        compose.onNodeWithText(text(R.string.map_attribution)).fetchSemanticsNode().boundsInRoot

    /** The screen without what [bars] cover. */
    private fun clearOfTheBars(): Rect {
        val screen = compose.onRoot().fetchSemanticsNode().boundsInRoot
        val density = Density(compose.activity)
        return Rect(
            screen.left + bars.getLeft(density, LayoutDirection.Ltr),
            screen.top + bars.getTop(density),
            screen.right - bars.getRight(density, LayoutDirection.Ltr),
            screen.bottom - bars.getBottom(density),
        )
    }

    /** Checks that the shell draws the map on the whole screen, with its credit. */
    private fun assertShowsTheMapAndItsCredit() {
        val map = compose.onNodeWithTag(stand).assertIsDisplayed().fetchSemanticsNode()
        assertEquals(compose.onRoot().fetchSemanticsNode().boundsInRoot, map.boundsInRoot)
        compose.onNodeWithText(text(R.string.map_attribution)).assertIsDisplayed()
        compose.onNodeWithText(text(R.string.map_failed)).assertDoesNotExist()
    }

    @Test
    fun whileTheMapLoadsSaysSoOverTheMapAndItsCredit() {
        show(MapState.LOADING)
        compose.onNodeWithText(text(R.string.map_loading)).assertIsDisplayed()
        assertShowsTheMapAndItsCredit()
        compose.onRoot().tryPerformAccessibilityChecks()
    }

    @Test
    fun onceTheMapIsReadyShowsItWithItsCreditAndNoStatus() {
        show(MapState.READY)
        compose.onNodeWithText(text(R.string.map_loading)).assertDoesNotExist()
        assertShowsTheMapAndItsCredit()
        compose.onRoot().tryPerformAccessibilityChecks()
    }

    @Test
    fun onAPhoneWhereNoAppOpensTheLicenceTheCreditOpensNothingAndTheShellStays() {
        val asked = mutableListOf<String?>()
        show(MapState.READY, noApp(asked))
        compose.onNodeWithText(text(R.string.map_attribution)).performClick()
        compose.waitForIdle()
        assertEquals(listOf<String?>("${Intent.ACTION_VIEW} $LICENCE"), asked)
        assertShowsTheMapAndItsCredit()
    }

    @Test
    fun theCreditStaysClearOfTheBarsOfTheSystemInTheCornerOfTheMap() {
        show(MapState.READY, insets = bars)
        val clear = clearOfTheBars()
        val credit = credit()
        assertEquals("the bottom of the credit", clear.bottom, credit.bottom, 0f)
        assertEquals("the right of the credit", clear.right, credit.right, 0f)
        assertTrue("the credit $credit starts in $clear", credit.left >= clear.left)
    }

    @Test
    fun withLargeTextTheCreditGoesOnMoreThanOneLineAndIsNeverCut() {
        show(MapState.READY, fontScale = 2f, insets = bars)
        val layouts = mutableListOf<TextLayoutResult>()
        compose
            .onNodeWithText(text(R.string.map_attribution))
            .assertIsDisplayed()
            .performSemanticsAction(SemanticsActions.GetTextLayoutResult) {
                assertTrue("the credit gives its layout", it(layouts))
            }
        val layout = layouts.single()
        // Wider than the screen, the credit wraps (docs/decisions/0020-credit-de-la-carte.md).
        assertTrue("the credit is on ${layout.lineCount} line(s)", layout.lineCount > 1)
        assertFalse("the credit is cut", layout.hasVisualOverflow)
        assertFalse("a line of the credit is cut", layout.isLineEllipsized(layout.lineCount - 1))
        // Whole on the screen, clear of the bars of the system.
        val clear = clearOfTheBars()
        val credit = credit()
        assertEquals("the bottom of the credit", clear.bottom, credit.bottom, 0f)
        assertTrue("the credit $credit is in $clear", credit.left >= clear.left)
        assertTrue("the credit $credit is in $clear", credit.right <= clear.right)
        assertTrue("the lines of the credit are in $credit", credit.height >= layout.size.height)
        assertShowsTheMapAndItsCredit()
        compose.onRoot().tryPerformAccessibilityChecks()
    }

    @Test
    fun theCreditTakesFromTheMapNoMoreThanTheSmallestTouchTarget() {
        val asked = mutableListOf<String?>()
        show(MapState.READY, noApp(asked))
        val credit = credit()
        // 48 dp: the smallest touch target of Android, which the accessibility checks ask for.
        val smallest = with(Density(compose.activity)) { 48.dp.roundToPx() }
        assertEquals("the height of what answers a tap", smallest.toFloat(), credit.height, 0f)
        // Just above it, a tap is for the map; just inside, it opens the licence.
        val above = Offset(credit.center.x, credit.top - 2f)
        compose.onRoot().performTouchInput { click(above) }
        compose.waitForIdle()
        assertEquals("the taps on the map", listOf(above), tapsOnTheMap)
        assertEquals("the links opened by a tap on the map", emptyList<String?>(), asked)
        compose.onRoot().performTouchInput { click(Offset(credit.center.x, credit.top + 2f)) }
        compose.waitForIdle()
        assertEquals("the taps on the map", listOf(above), tapsOnTheMap)
        assertEquals(listOf<String?>("${Intent.ACTION_VIEW} $LICENCE"), asked)
    }

    @Test
    fun onceTheMapFailedSaysSoInItsPlaceWithoutItsCredit() {
        val background = show(MapState.FAILED).bg
        compose.onNodeWithText(text(R.string.map_failed)).assertIsDisplayed()
        compose.onNodeWithTag(stand).assertDoesNotExist()
        compose.onNodeWithText(text(R.string.map_attribution)).assertDoesNotExist()
        compose.onNodeWithText(text(R.string.map_loading)).assertDoesNotExist()
        // On the background of the palette. Black is also what an empty capture gives: the
        // texts must be drawn on it.
        val pixels = compose.onNodeWithTag(SHELL).captureToImage().toPixelMap()
        assertEquals(background, pixels[1, 1])
        var drawn = 0
        for (x in 0 until pixels.width) {
            for (y in 0 until pixels.height) {
                if (pixels[x, y] != background) {
                    drawn += 1
                }
            }
        }
        assertTrue("the shell draws its texts on its background", drawn > 0)
        compose.onRoot().tryPerformAccessibilityChecks()
    }
}
