package io.github.quentingimenez.schuss

import android.app.Application
import android.content.ComponentCallbacks2
import android.os.SystemClock
import androidx.activity.compose.setContent
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.lifecycle.Lifecycle
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.quentingimenez.schuss.core.Appearance
import io.github.quentingimenez.schuss.core.GLYPHS
import io.github.quentingimenez.schuss.core.Scheme
import io.github.quentingimenez.schuss.core.Theme
import io.github.quentingimenez.schuss.core.styleFile
import io.github.quentingimenez.schuss.core.withGlyphs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import java.io.FileNotFoundException
import java.util.concurrent.atomic.AtomicInteger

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

    /**
     * The frames that the map, at rest, draws in the half second after the system has [told] the
     * app. MapLibre draws one once it has freed what it can, and none at rest.
     */
    private fun framesOnceTold(told: (Application) -> Unit): Int {
        val view = view()
        val frames = AtomicInteger()
        val counting =
            MapView.OnDidFinishRenderingFrameWithStatsListener { _, _ -> frames.incrementAndGet() }
        compose.runOnUiThread { view.addOnDidFinishRenderingFrameListener(counting) }
        SystemClock.sleep(REST)
        val first = frames.get()
        SystemClock.sleep(WINDOW)
        assertEquals("the frames of a map at rest", first, frames.get())
        compose.runOnUiThread { told(compose.activity.application) }
        SystemClock.sleep(WINDOW)
        return frames.get() - first
    }

    @Test
    fun freesTheMemoryOfTheMapWhenTheSystemRunsLow() {
        @Suppress("DEPRECATION")
        val frames = framesOnceTold { it.onLowMemory() }
        assertTrue("MapLibre was told to free its memory: it draws $frames frames", frames > 0)
    }

    @Test
    fun freesTheMemoryOfTheMapWhenTheSystemAsksTheAppInTheBackgroundToTrimIts() {
        // What the system still asks since Android 14, where onLowMemory is never called.
        val frames = framesOnceTold { it.onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_BACKGROUND) }
        assertTrue("MapLibre was told to free its memory: it draws $frames frames", frames > 0)
    }

    @Test
    fun leavesTheMapAloneWhenTheAppOnlyLeavesTheScreenOrTheConfigurationChanges() {
        val hidden = ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN
        assertEquals("frames once hidden", 0, framesOnceTold { it.onTrimMemory(hidden) })
        val same = compose.activity.resources.configuration
        assertEquals("frames", 0, framesOnceTold { it.onConfigurationChanged(same) })
    }

    @Test
    fun aMapToldToTrimItsMemoryWhileItsActivityIsStoppedDrawsAgainOnceTheAppIsBack() {
        // The system asks an app in the background from this level on: its activity is stopped.
        val view = view()
        val frames = AtomicInteger()
        val counting =
            MapView.OnDidFinishRenderingFrameWithStatsListener { _, _ -> frames.incrementAndGet() }
        compose.runOnUiThread { view.addOnDidFinishRenderingFrameListener(counting) }
        SystemClock.sleep(REST)
        val scenario = compose.activityRule.scenario
        scenario.moveToState(Lifecycle.State.CREATED)
        val stopped = frames.get()
        scenario.onActivity {
            it.application.onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_BACKGROUND)
        }
        SystemClock.sleep(WINDOW)
        assertEquals("the frames of a map whose activity is stopped", stopped, frames.get())
        scenario.moveToState(Lifecycle.State.RESUMED)
        SystemClock.sleep(WINDOW)
        val back = frames.get() - stopped
        assertTrue("the map draws again once the app is back: it draws $back frames", back > 0)
    }

    private companion object {
        /**
         * How long after its style a map is at rest, and how long frames are counted, in ms. A
         * map whose view stays covered is asked for frames for 2 s (40 frames, 50 ms apart).
         */
        const val REST = 2_500L
        const val WINDOW = 500L

        /** How long the map may take to load its style, in ms. */
        const val TIMEOUT = 10_000L
    }
}
