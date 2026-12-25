package io.github.quentingimenez.schuss

import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.runner.lifecycle.ActivityLifecycleCallback
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.maplibre.android.maps.MapView
import java.util.concurrent.CopyOnWriteArrayList

/**
 * The frames of the map in an app that a phone starts, with no rule of Compose. MapLibre asks
 * for none after a frame that failed: the app asks for frames while the view stays covered.
 */
@RunWith(AndroidJUnit4::class)
class FirstFramesTest {
    private val frames = CopyOnWriteArrayList<Long>()

    @Volatile private var loaded = 0L

    @Volatile private var map: MapView? = null

    /** Notes what [view] does, and if [held] covers it again after each frame that finishes. */
    private fun watch(
        view: MapView,
        held: Boolean,
    ) {
        map = view
        view.addOnDidFinishLoadingStyleListener { loaded = SystemClock.uptimeMillis() }
        // MapLibre uncovers its view from a listener of this kind, added before this one.
        view.addOnDidFinishRenderingFrameListener(
            MapView.OnDidFinishRenderingFrameWithStatsListener { _, _ ->
                frames += SystemClock.uptimeMillis()
                if (held) view.foreground = ColorDrawable(Color.MAGENTA)
            },
        )
    }

    /**
     * Starts the app, and counts the frames that its map finishes in the [WINDOW] that starts
     * [from] ms after its style has loaded. The map is watched from the first layout of the
     * activity, before its style loads; [held], its view stays covered as a lost frame leaves it.
     */
    private fun framesOfAStart(
        held: Boolean,
        from: Long,
    ): Int {
        val watching =
            ActivityLifecycleCallback { activity, stage ->
                val root = activity.window.decorView
                if (stage == Stage.RESUMED) {
                    root.viewTreeObserver.addOnGlobalLayoutListener {
                        if (map == null) mapView(root)?.let { watch(it, held) }
                    }
                }
            }
        val activities = ActivityLifecycleMonitorRegistry.getInstance()
        activities.addLifecycleCallback(watching)
        try {
            ActivityScenario.launch(MainActivity::class.java).use {
                val deadline = SystemClock.uptimeMillis() + TIMEOUT
                while (loaded == 0L && SystemClock.uptimeMillis() < deadline) SystemClock.sleep(20)
                assertTrue("the style of the map has loaded", loaded != 0L)
                SystemClock.sleep(loaded + from + WINDOW - SystemClock.uptimeMillis())
                return frames.count { it - loaded in from until from + WINDOW }
            }
        } finally {
            activities.removeLifecycleCallback(watching)
        }
    }

    @Test
    fun aMapWhoseViewStaysCoveredIsAskedForFrames() {
        assertTrue("a map whose view stays covered draws frames", framesOfAStart(true, ASKED) > 0)
    }

    @Test
    fun aMapWhoseViewStaysCoveredIsAskedForNothingAfterTheLastFrame() {
        assertEquals("the frames of a map asked for all it may", 0, framesOfAStart(true, DONE))
    }

    @Test
    fun aMapWhoseViewIsUncoveredIsAskedForNothing() {
        assertEquals("the frames of a map at rest", 0, framesOfAStart(held = false, from = ASKED))
        assertNull("what covers the view of the map", checkNotNull(map).foreground)
    }

    private companion object {
        /** How long the map may take to load its style, and how long frames are counted, in ms. */
        const val TIMEOUT = 10_000L
        const val WINDOW = 500L

        /** After the style, in ms: a map at rest draws no more, then one asked for all it may. */
        const val ASKED = 1_000L
        const val DONE = 3_500L
    }
}
