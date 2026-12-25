package io.github.quentingimenez.schuss

import androidx.activity.compose.setContent
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.quentingimenez.schuss.core.Appearance
import io.github.quentingimenez.schuss.core.GLYPHS
import io.github.quentingimenez.schuss.core.Scheme
import io.github.quentingimenez.schuss.core.Theme
import io.github.quentingimenez.schuss.core.styleFile
import io.github.quentingimenez.schuss.core.withGlyphs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import java.io.FileNotFoundException

/**
 * What the app asks of MapLibre, read on its own objects, on a device: the style it loads and
 * the controls it hides. Run once with the system light and once dark (the argument `scheme`).
 */
@RunWith(AndroidJUnit4::class)
class MapLibreTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    /** The view of MapLibre in the window of the app, once the shell says its map has loaded. */
    private fun view(): MapView {
        val loading = compose.activity.getString(R.string.map_loading)
        compose.waitUntil("the map has loaded", TIMEOUT) {
            compose.onAllNodesWithText(loading).fetchSemanticsNodes().isEmpty()
        }
        val root = compose.activity.window.decorView
        return checkNotNull(compose.runOnUiThread<MapView?> { mapView(root) })
    }

    /** What [read] gives of the map of [view], which is ready. */
    private fun <T> map(
        view: MapView,
        read: (MapLibreMap) -> T,
    ): T {
        val values = mutableListOf<T>()
        compose.runOnUiThread { view.getMapAsync { values += read(it) } }
        return values.single()
    }

    @Test
    fun loadsTheStyleOfGivreInTheSchemeOfTheSystemWithTheGlyphsOfTheApp() {
        val scheme = if (argument("scheme") == "dark") Scheme.DARK else Scheme.LIGHT
        givre(compose.activity)
        val file = styleFile(Appearance(Theme.GIVRE, scheme))
        val asset =
            compose.activity.assets
                .open(file)
                .use { it.reader().readText() }
        assertEquals(withGlyphs(asset, GLYPHS), map(view()) { it.style?.json })
    }

    @Test
    fun hidesTheLogoTheAttributionButtonAndTheCompassOfMapLibre() {
        val shown =
            map(view()) {
                val controls = it.uiSettings
                listOf(
                    "logo" to controls.isLogoEnabled,
                    "attribution" to controls.isAttributionEnabled,
                    "compass" to controls.isCompassEnabled,
                )
            }
        assertEquals(emptyList<String>(), shown.filter { it.second }.map { it.first })
    }

    @Test
    fun aStyleThatCannotBeReadFailsTheMapAndTheAppStays() {
        // The screen of the app, on a phone whose assets have lost the style.
        compose.runOnUiThread {
            compose.activity.setContent {
                MapScreen(version = "0.0.0") { file -> throw FileNotFoundException(file) }
            }
        }
        compose.waitForIdle()
        val text = { id: Int -> compose.activity.getString(id) }
        compose.onNodeWithText(text(R.string.map_failed)).assertIsDisplayed()
        compose.onNodeWithText(text(R.string.map_loading)).assertDoesNotExist()
        compose.onNodeWithText(text(R.string.map_attribution)).assertDoesNotExist()
        val root = compose.activity.window.decorView
        assertNull("the view of MapLibre", compose.runOnUiThread<MapView?> { mapView(root) })
    }

    private companion object {
        /** How long the map may take to load its style, in ms. */
        const val TIMEOUT = 10_000L
    }
}
