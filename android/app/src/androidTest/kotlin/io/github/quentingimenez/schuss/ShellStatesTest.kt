package io.github.quentingimenez.schuss

import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.accessibility.enableAccessibilityChecks
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.tryPerformAccessibilityChecks
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.quentingimenez.schuss.core.LICENCE
import io.github.quentingimenez.schuss.core.MapState
import io.github.quentingimenez.schuss.design.SchussPalette
import org.junit.Assert.assertEquals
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

    private fun text(id: Int): String = compose.activity.getString(id)

    /**
     * Shows the shell in [state] in place of the one of the activity; returns its palette. Its
     * credit opens the licence with [links], those of the system when null.
     */
    private fun show(
        state: MapState,
        links: UriHandler? = null,
    ): SchussPalette {
        val palette = givre(compose.activity)
        compose.enableAccessibilityChecks()
        compose.runOnUiThread {
            compose.activity.setContent {
                val opening = links ?: LocalUriHandler.current
                CompositionLocalProvider(LocalUriHandler provides opening) {
                    Shell(palette = palette, version = "0.0.0", state = state) {
                        Box(Modifier.fillMaxSize().background(palette.mapBase).testTag(stand))
                    }
                }
            }
        }
        compose.waitForIdle()
        return palette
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
        // What the system answers when no app opens an address (UriHandler.openUri).
        val asked = mutableListOf<String>()
        val none =
            object : UriHandler {
                override fun openUri(uri: String) {
                    asked += uri
                    throw IllegalArgumentException("no app opens $uri")
                }
            }
        show(MapState.READY, none)
        compose.onNodeWithText(text(R.string.map_attribution)).performClick()
        compose.waitForIdle()
        assertEquals(listOf(LICENCE), asked)
        assertShowsTheMapAndItsCredit()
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
