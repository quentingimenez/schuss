package io.github.quentingimenez.schuss

import android.annotation.SuppressLint
import android.app.Application
import android.content.ComponentCallbacks2
import android.content.Context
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
import io.github.quentingimenez.schuss.core.MapEvent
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
import org.maplibre.android.maps.MapLibreMapOptions
import org.maplibre.android.maps.MapView
import java.io.FileNotFoundException
import java.util.concurrent.CopyOnWriteArrayList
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

    /**
     * Shows the map of the app alone, in a view of MapLibre that notes itself each time the app
     * tells it to free its memory, and gives what it notes from then on.
     */
    private fun freedOfTheMapAlone(): List<MapView> {
        org.junit.Assume.assumeTrue(Sabotage.bounded)
        val freed = CopyOnWriteArrayList<MapView>()
        val loaded = AtomicInteger()
        val scheme = if (argument("scheme") == "dark") Scheme.DARK else Scheme.LIGHT
        val activity = compose.activity
        compose.runOnUiThread {
            activity.setContent {
                StyledMap(
                    appearance = Appearance(Theme.GIVRE, scheme),
                    base = givre(activity).mapBase,
                    read = { file -> activity.assets.open(file).use { it.reader().readText() } },
                    make = { context, options -> Noting(context, options, freed) },
                ) { if (it == MapEvent.LOADED) loaded.incrementAndGet() }
            }
        }
        compose.waitUntil("the map has loaded", TIMEOUT) { loaded.get() > 0 }
        return freed
    }

    /**
     * What [told] gives while the activity is stopped. The activity comes back after: the
     * scenario of the rule does not close an activity that it has left stopped.
     */
    private fun <T> onceStopped(told: () -> T): T {
        val scenario = compose.activityRule.scenario
        scenario.moveToState(Lifecycle.State.CREATED)
        try {
            return told()
        } finally {
            scenario.moveToState(Lifecycle.State.RESUMED)
        }
    }

    /**
     * The views among [freed] that the app frees when the system asks it to trim its memory at
     * [level]. The app hears the system on the main thread, where nothing else frees meanwhile.
     */
    private fun freedOnceToldToTrim(
        freed: List<MapView>,
        level: Int,
    ): List<MapView> =
        compose.runOnUiThread<List<MapView>> {
            val before = freed.size
            compose.activity.application.onTrimMemory(level)
            freed.drop(before)
        }

    @Test
    fun aMapWhoseActivityIsStoppedIsToldToFreeItsMemoryWhenTheSystemAsksTheAppToTrimIts() {
        // The system asks an app in the background from this level on: its activity is stopped.
        val freed = freedOfTheMapAlone()
        val root = compose.activity.window.decorView
        val view = checkNotNull(compose.runOnUiThread<MapView?> { mapView(root) })
        val background = ComponentCallbacks2.TRIM_MEMORY_BACKGROUND
        val told = onceStopped { List(2) { freedOnceToldToTrim(freed, background) } }
        assertEquals("the views freed each time", listOf(listOf(view), listOf(view)), told)
    }

    @Test
    fun aMapWhoseActivityIsStoppedKeepsItsMemoryWhenTheAppOnlyLeavesTheScreen() {
        val freed = freedOfTheMapAlone()
        val hidden = ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN
        val told = onceStopped { freedOnceToldToTrim(freed, hidden) }
        assertEquals("the views freed", emptyList<MapView>(), told)
    }

    @Test
    fun aMapThatTheScreenHasDroppedIsNotToldToFreeItsMemory() {
        val freed = freedOfTheMapAlone()
        compose.runOnUiThread { compose.activity.setContent {} }
        compose.waitForIdle()
        val root = compose.activity.window.decorView
        assertNull("the view of MapLibre", compose.runOnUiThread<MapView?> { mapView(root) })
        val told = freedOnceToldToTrim(freed, ComponentCallbacks2.TRIM_MEMORY_BACKGROUND)
        assertEquals("the views freed", emptyList<MapView>(), told)
    }

    /** A view of MapLibre that adds itself to [freed] when it is told to free its memory. */
    @SuppressLint("ViewConstructor")
    private class Noting(
        context: Context,
        options: MapLibreMapOptions,
        private val freed: MutableList<MapView>,
    ) : MapView(context, options) {
        override fun onLowMemory() {
            freed += this
            super.onLowMemory()
        }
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
