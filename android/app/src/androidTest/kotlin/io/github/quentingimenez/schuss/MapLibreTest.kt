package io.github.quentingimenez.schuss

import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.quentingimenez.schuss.core.Appearance
import io.github.quentingimenez.schuss.core.GLYPHS
import io.github.quentingimenez.schuss.core.Scheme
import io.github.quentingimenez.schuss.core.Theme
import io.github.quentingimenez.schuss.core.styleFile
import io.github.quentingimenez.schuss.core.withGlyphs
import org.junit.Assert.assertEquals
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger

/**
 * What the app asks of MapLibre, read on its own objects, on a device: the style it loads, the
 * controls it hides, and the frames it draws. Run once with the system light and once dark (the
 * argument `scheme`).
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
        val found = mutableListOf<MapView>()
        compose.runOnUiThread {
            val views = mutableListOf<View>(compose.activity.window.decorView)
            while (views.isNotEmpty()) {
                val view = views.removeAt(0)
                found += listOfNotNull(view as? MapView)
                val group = view as? ViewGroup
                views += (0 until (group?.childCount ?: 0)).mapNotNull { group?.getChildAt(it) }
            }
        }
        return found.single()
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

    /** Whether the colour that covers the surface of [view] until its first frames is there. */
    private fun covered(view: MapView): Boolean {
        var covered = true
        compose.runOnUiThread { covered = view.foreground != null }
        return covered
    }

    @Test
    fun drawsItsFirstFramesAndDropsTheColourThatCoveredItsSurface() {
        val view = view()
        val frames = AtomicInteger()
        val errors = CopyOnWriteArrayList<String>()
        compose.runOnUiThread {
            view.addOnDidFinishRenderingFrameListener(
                MapView.OnDidFinishRenderingFrameListener { _, _, _ -> frames.incrementAndGet() },
            )
            view.addOnRenderErrorListener(
                object : MapView.OnRenderErrorListener {
                    override fun onRenderError() = Unit

                    override fun onRenderError(message: String) {
                        errors += message
                    }
                },
            )
        }
        // MapLibre drops the foreground of its view once it has drawn three frames of its style.
        val deadline = SystemClock.uptimeMillis() + TIMEOUT
        while (covered(view) && SystemClock.uptimeMillis() < deadline) {
            SystemClock.sleep(100)
        }
        if (covered(view)) {
            // What tells a map at rest from a map that cannot draw: the frames it draws when asked.
            val atRest = frames.get()
            repeat(5) {
                compose.runOnUiThread { view.getMapAsync { it.triggerRepaint() } }
                SystemClock.sleep(200)
            }
            fail(
                "the view of MapLibre is still covered after $TIMEOUT ms. Frames drawn since the " +
                    "style loaded: $atRest, then ${frames.get() - atRest} once asked to repaint; " +
                    "still covered after them: ${covered(view)}; errors of the renderer: $errors",
            )
        }
    }

    private companion object {
        /** How long the map may take to load its style and draw its first frames, in ms. */
        const val TIMEOUT = 10_000L
    }
}
