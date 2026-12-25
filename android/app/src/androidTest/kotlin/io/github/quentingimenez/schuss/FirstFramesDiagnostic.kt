package io.github.quentingimenez.schuss

import android.os.Build
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.maplibre.android.maps.MapView
import java.util.concurrent.CopyOnWriteArrayList

private const val STARTS = 30
private const val WAIT = 3_000L
private const val TIMEOUT = 10_000L

/** One start of the app: when its map was uncovered, if ever, and what was seen. */
private class Start(
    val index: Int,
    val uncovered: Long?,
    val events: List<String>,
    val atRest: String,
    val asked: String,
    val log: List<String>,
)

/** The views of MapLibre under [root]. Called on the main thread. */
private fun mapViews(root: View): List<MapView> {
    val found = mutableListOf<MapView>()
    val views = mutableListOf(root)
    while (views.isNotEmpty()) {
        val view = views.removeAt(0)
        found += listOfNotNull(view as? MapView)
        val group = view as? ViewGroup
        views += (0 until (group?.childCount ?: 0)).mapNotNull { group?.getChildAt(it) }
    }
    return found
}

/** The lines of the log of this process that MapLibre wrote, the last ones. */
private fun log(): List<String> =
    try {
        val command = arrayOf("logcat", "-d", "-v", "threadtime", "-t", "400")
        Runtime
            .getRuntime()
            .exec(command)
            .inputStream
            .bufferedReader()
            .readLines()
            .filter { "Mbgl" in it || "MapLibre" in it || "RenderThread" in it || "EGL" in it }
            .takeLast(40)
    } catch (e: java.io.IOException) {
        listOf("log not read: $e")
    }

/**
 * Starts the app once and waits for its map to be uncovered. [onMain] runs a block on the main
 * thread, and [launched] is what the test does once the activity is resumed, before it waits.
 */
private fun start(
    index: Int,
    traced: Boolean,
    onMain: (() -> Unit) -> Unit,
    launched: () -> Unit,
): Start {
    try {
        Runtime.getRuntime().exec(arrayOf("logcat", "-c")).waitFor()
    } catch (_: java.io.IOException) {
        // The log is then the one of the starts before too.
    }
    FirstFrames.start(traced)
    ActivityScenario.launch(MainActivity::class.java).use { scenario ->
        FirstFrames.mark("test: the activity is resumed")
        var root: View? = null
        scenario.onActivity { root = it.window.decorView }
        launched()
        var view: MapView? = null
        var uncovered: Long? = null
        val look = {
            onMain {
                view = root?.let { mapViews(it).singleOrNull() }
                if (uncovered == null && view != null && view?.foreground == null) {
                    uncovered = FirstFrames.now()
                }
            }
        }
        look()
        while (uncovered == null && FirstFrames.now() < WAIT) {
            SystemClock.sleep(25)
            look()
        }
        var atRest = ""
        var asked = ""
        var lines = emptyList<String>()
        val map = view
        if (uncovered == null && map != null) {
            lines = log()
            onMain { atRest = FirstFrames.renderThread(map) }
            // What tells a map at rest from a map that cannot draw: what it does when asked.
            val frames = CopyOnWriteArrayList<Long>()
            val ran = CopyOnWriteArrayList<Long>()
            onMain {
                map.addOnDidFinishRenderingFrameListener(
                    MapView.OnDidFinishRenderingFrameListener { _, _, _ ->
                        frames += FirstFrames.now()
                    },
                )
                map.queueEvent { ran += FirstFrames.now() }
            }
            SystemClock.sleep(200)
            val before = "an event given to its thread at ${FirstFrames.now() - 200} ran at $ran"
            val at = FirstFrames.now()
            FirstFrames.mark("test: asks for one frame")
            onMain { map.getMapAsync { it.triggerRepaint() } }
            SystemClock.sleep(1_000)
            look()
            asked = "$before; asked for a frame at $at: frames at $frames, uncovered at $uncovered"
        }
        return Start(index, uncovered, FirstFrames.events.toList(), atRest, asked, lines)
    }
}

/** What [starts] say, as the message of a failure: the report of a green run is not kept. */
private fun report(
    name: String,
    starts: List<Start>,
): String {
    val covered = starts.filter { it.asked.isNotEmpty() }
    val text = StringBuilder()
    text.append("DIAGNOSTIC $name, API ${Build.VERSION.SDK_INT}: ${covered.size} of ")
    text.append("${starts.size} starts left the map covered for $WAIT ms: ")
    text.append("${covered.map { it.index }}.\n")
    for (start in starts) {
        val frames = start.events.filter { "frame: did finish" in it }
        val counted = frames.count { "style loaded true" in it }
        val idle = start.events.filter { "did become idle" in it }.map { it.substringBefore(' ') }
        val draws = start.events.count { "gl: onDrawFrame" in it }
        text.append("start ${start.index}: uncovered at ${start.uncovered}; ${frames.size} ")
        text.append("frames, $counted with the style loaded; $draws draws; idle at $idle. ")
        text.append("${start.asked}\n")
    }
    // The runner cuts a message at 64 KiB: two timelines of each kind, and their first events.
    val shown = starts.filter { it.asked.isEmpty() }.take(2) + covered.take(2)
    for (start in shown) {
        text.append("\nSTART ${start.index}, uncovered at ${start.uncovered}. ")
        text.append("At rest: ${start.atRest}\n")
        text.append(start.events.take(90).joinToString("\n")).append("\n")
        text.append(start.log.takeLast(15).joinToString("\n") { "log: $it" }).append("\n")
    }
    return text.toString()
}

/** The app as a phone starts it: no rule of Compose drives its frames. */
@RunWith(AndroidJUnit4::class)
class FirstFramesInTheAppDiagnostic {
    private val onMain: (() -> Unit) -> Unit = { block ->
        InstrumentationRegistry.getInstrumentation().runOnMainSync { block() }
    }

    @Test
    fun startsOfTheAppWithoutTrace() {
        fail(report("in the app, no trace", (1..STARTS).map { start(it, false, onMain) {} }))
    }

    @Test
    fun startsOfTheAppWithTrace() {
        fail(report("in the app, traced", (1..STARTS).map { start(it, true, onMain) {} }))
    }
}

/** The app as MapLibreTest sees it: under the rule of Compose, waiting as that test waits. */
@RunWith(AndroidJUnit4::class)
class FirstFramesUnderTheRuleDiagnostic {
    @get:Rule
    val compose = createEmptyComposeRule()

    private val loaded = {
        val loading =
            InstrumentationRegistry
                .getInstrumentation()
                .targetContext
                .getString(R.string.map_loading)
        compose.waitUntil("the map has loaded", TIMEOUT) {
            compose.onAllNodesWithText(loading).fetchSemanticsNodes().isEmpty()
        }
        FirstFrames.mark("test: sees that the map has loaded")
    }

    @Test
    fun startsUnderTheRuleWithoutTrace() {
        val starts = (1..STARTS).map { start(it, false, compose::runOnUiThread, loaded) }
        fail(report("under the rule of Compose, no trace", starts))
    }

    @Test
    fun startsUnderTheRuleWithTrace() {
        val starts = (1..STARTS).map { start(it, true, compose::runOnUiThread, loaded) }
        fail(report("under the rule of Compose, traced", starts))
    }
}
