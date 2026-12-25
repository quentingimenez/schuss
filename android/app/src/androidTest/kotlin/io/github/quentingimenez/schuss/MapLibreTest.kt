package io.github.quentingimenez.schuss

import android.os.SystemClock
import android.view.SurfaceView
import android.view.View
import android.view.ViewGroup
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
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import java.io.FileNotFoundException
import java.util.concurrent.CopyOnWriteArrayList

/**
 * What the app asks of MapLibre, read on its own objects, on a device: the style it loads, the
 * controls it hides, and the frames it draws. Run once with the system light and once dark (the
 * argument `scheme`).
 */
@RunWith(AndroidJUnit4::class)
class MapLibreTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    /** The views under [root], itself included. */
    private fun views(root: View): List<View> {
        val found = mutableListOf<View>()
        compose.runOnUiThread {
            val views = mutableListOf(root)
            while (views.isNotEmpty()) {
                val view = views.removeAt(0)
                found += view
                val group = view as? ViewGroup
                views += (0 until (group?.childCount ?: 0)).mapNotNull { group?.getChildAt(it) }
            }
        }
        return found
    }

    /** The views of MapLibre in the window of the app. */
    private fun mapViews(): List<MapView> =
        views(compose.activity.window.decorView).filterIsInstance<MapView>()

    /** The view of MapLibre in the window of the app, once the shell says its map has loaded. */
    private fun view(): MapView {
        val loading = compose.activity.getString(R.string.map_loading)
        compose.waitUntil("the map has loaded", TIMEOUT) {
            compose.onAllNodesWithText(loading).fetchSemanticsNodes().isEmpty()
        }
        return mapViews().single()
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

    /** Whether [view] has a surface to draw on. */
    private fun hasSurface(view: MapView): Boolean {
        val surfaces = views(view).filterIsInstance<SurfaceView>()
        var valid = false
        compose.runOnUiThread { valid = surfaces.any { it.holder.surface.isValid } }
        return valid
    }

    @Test
    fun drawsItsFirstFramesAndDropsTheColourThatCoveredItsSurface() {
        val started = SystemClock.uptimeMillis()
        val now = { SystemClock.uptimeMillis() - started }
        // The view as soon as the shell has it: each frame it draws from then on is counted.
        compose.waitUntil("the shell has the view of MapLibre", TIMEOUT) { mapViews().isNotEmpty() }
        val view = mapViews().single()
        val frames = CopyOnWriteArrayList<Long>()
        val errors = CopyOnWriteArrayList<String>()
        compose.runOnUiThread {
            view.addOnDidFinishRenderingFrameListener(
                MapView.OnDidFinishRenderingFrameListener { _, _, _ -> frames += now() },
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
        val listening = now()
        view()
        val loaded = now()
        // MapLibre drops the foreground of its view once it has drawn three frames of its style.
        var surface: Long? = null
        val deadline = SystemClock.uptimeMillis() + TIMEOUT
        while (covered(view) && SystemClock.uptimeMillis() < deadline) {
            if (surface == null && hasSurface(view)) {
                surface = now()
            }
            SystemClock.sleep(50)
        }
        if (covered(view)) {
            // What tells a map at rest from a map that cannot draw: the frames it draws when asked.
            val atRest = frames.toList()
            val asked = now()
            repeat(5) {
                compose.runOnUiThread { view.getMapAsync { it.triggerRepaint() } }
                SystemClock.sleep(200)
            }
            val size = "${view.width} x ${view.height}"
            val shown = "attached ${view.isAttachedToWindow}, shown ${view.isShown}, $size"
            fail(
                "the view of MapLibre is still covered after $TIMEOUT ms. In ms since the test " +
                    "started: it counts the frames from $listening, sees the style loaded at " +
                    "$loaded and a surface at $surface, and the frames are drawn at $atRest. " +
                    "Asked to repaint at $asked, it draws ${frames.size - atRest.size} frames, " +
                    "the first ones at ${frames.drop(atRest.size).take(5)}; still covered after " +
                    "them: ${covered(view)}. The view: $shown. Errors of the renderer: $errors",
            )
        }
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
        assertEquals("the views of MapLibre", emptyList<MapView>(), mapViews())
    }

    private companion object {
        /** How long the map may take to load its style and draw its first frames, in ms. */
        const val TIMEOUT = 10_000L
    }
}
