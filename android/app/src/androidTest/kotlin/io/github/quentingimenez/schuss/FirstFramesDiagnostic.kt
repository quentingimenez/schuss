package io.github.quentingimenez.schuss

import android.app.Activity
import android.app.Application
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.RunWith
import org.maplibre.android.maps.MapView
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch

private const val STARTS = 30
private const val VARIANT = 30
private const val WAIT = 3_000L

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

/**
 * What the test does to the map of each activity that resumes, from its first layout, while on:
 * [way] is "lose" (an error of OpenGL pending after each draw), "block" (the thread that draws
 * stopped after its first draw) or "hold" (the view covered again after each frame).
 */
private class LostFrames(
    private val way: String,
) : Application.ActivityLifecycleCallbacks {
    @Volatile
    var on = true

    val released = CountDownLatch(1)

    private fun act(view: MapView) {
        when (way) {
            "lose" -> FirstFrames.loseFrames(view) { on }
            "block" -> FirstFrames.block(view, released)
            else ->
                // MapLibre uncovers its view from a listener of this kind, added before this one.
                view.addOnDidFinishRenderingFrameListener(
                    MapView.OnDidFinishRenderingFrameWithStatsListener { _, _ ->
                        if (on) {
                            view.foreground = ColorDrawable(Color.MAGENTA)
                        }
                    },
                )
        }
    }

    override fun onActivityResumed(activity: Activity) {
        val root = activity.window.decorView
        root.viewTreeObserver.addOnGlobalLayoutListener(
            object : ViewTreeObserver.OnGlobalLayoutListener {
                override fun onGlobalLayout() {
                    val view = mapViews(root).singleOrNull() ?: return
                    root.viewTreeObserver.removeOnGlobalLayoutListener(this)
                    act(view)
                }
            },
        )
    }

    override fun onActivityCreated(
        activity: Activity,
        state: Bundle?,
    ) = Unit

    override fun onActivityStarted(activity: Activity) = Unit

    override fun onActivityPaused(activity: Activity) = Unit

    override fun onActivityStopped(activity: Activity) = Unit

    override fun onActivitySaveInstanceState(
        activity: Activity,
        state: Bundle,
    ) = Unit

    override fun onActivityDestroyed(activity: Activity) = Unit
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
            .filter { " E " in it || " F " in it || "Mbgl" in it || "EGL" in it }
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
    lost: Long = 0,
    way: String = "lose",
    wait: Long = WAIT,
    whole: Boolean = false,
    launched: () -> Unit,
): Start {
    // What [way] does lasts until [lost] ms after the style has loaded, if it is not zero.
    val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext
    val losing = LostFrames(way)
    if (lost > 0) {
        (app as Application).registerActivityLifecycleCallbacks(losing)
    }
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
        // [whole]: the start is watched for all of [wait], uncovered or not.
        while ((whole || uncovered == null) && FirstFrames.now() < wait) {
            SystemClock.sleep(25)
            val loaded = FirstFrames.events.firstOrNull { "its style has loaded" in it }
            val since = loaded?.substringBefore(' ')?.toLong()
            if (lost > 0 && losing.on && since != null && FirstFrames.now() >= since + lost) {
                losing.on = false
                losing.released.countDown()
                FirstFrames.mark("test: stops what it does to the map")
            }
            look()
        }
        losing.released.countDown()
        (app as Application).unregisterActivityLifecycleCallbacks(losing)
        var atRest = ""
        var asked = ""
        val lines = log()
        val map = view
        if (uncovered == null && map != null) {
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
        // Before the test asks for a frame: what the app did alone.
        val alone = start.events.takeWhile { "test: asks for one frame" !in it }
        val frames = alone.filter { "frame: did finish" in it }
        val counted = frames.count { "style loaded true" in it }
        val draws = alone.count { "gl: onDrawFrame" in it }
        val thrown = alone.filter { "log: E" in it }.map { it.substringBefore(" log:") }
        val errors = "${thrown.size} from ${thrown.firstOrNull()} to ${thrown.lastOrNull()}"
        // Which draw threw: the draws that returned between the style and the error, and one.
        val styled = alone.dropWhile { "its style has loaded" !in it }
        val threw = styled.takeWhile { "log: E" !in it }.count { "gl: onDrawFrame" in it } + 1
        val odd = start.log.count { "eglCodecCommon" in it }
        // The frames that finish in each half second after the style has loaded.
        val all = start.events.takeWhile { "test: asks for one frame" !in it }
        val loaded = all.firstOrNull { "its style has loaded" in it }?.substringBefore(' ')
        val since = loaded?.toLong() ?: 0L
        val finished = all.filter { "frame: did finish" in it }.map { it.substringBefore(' ') }
        val after = finished.map { it.toLong() - since }.filter { it >= 0 }
        val halves = (0L until 12L).map { half -> after.count { it / 500 == half } }
        val seen = (all.lastOrNull()?.substringBefore(' ')?.toLong() ?: 0L) - since
        val pending = "style at $loaded, seen $seen ms after, frames by half second $halves"
        // A frame that started and did not finish before the next one started, or at all.
        var unfinished = 0
        var open = false
        for (event in alone) {
            if ("frame: will start" in event) {
                unfinished += if (open) 1 else 0
                open = true
            } else if ("frame: did finish" in event) {
                open = false
            }
        }
        unfinished += if (open) 1 else 0
        val retried = alone.count { "retry: asks" in it }
        text.append("start ${start.index}: uncovered at ${start.uncovered}; ${frames.size} ")
        text.append("frames finished, $counted with the style loaded, $unfinished not ")
        text.append("finished; $draws draws; $retried retries; errors $errors, at draw $threw ")
        text.append("after the style; $odd lines of eglCodecCommon; pending $pending. ")
        text.append("${start.asked}\n")
    }
    // The runner cuts a message at 64 KiB: two timelines of each kind, and their first events.
    val shown = starts.filter { it.asked.isEmpty() }.take(1) + covered.take(2)
    for (start in shown) {
        text.append("\nSTART ${start.index}, uncovered at ${start.uncovered}. ")
        text.append("At rest: ${start.atRest}\n")
        text.append(start.events.take(90).joinToString("\n")).append("\n")
        text.append(start.log.takeLast(25).joinToString("\n") { "log: $it" }).append("\n")
    }
    return text.toString()
}

/** The app as a phone starts it: no rule of Compose drives its frames. */
@RunWith(AndroidJUnit4::class)
class FirstFramesDiagnostic {
    private val onMain: (() -> Unit) -> Unit = { block ->
        InstrumentationRegistry.getInstrumentation().runOnMainSync { block() }
    }

    /** The style of Givre light, with the layers that [keep] keeps. */
    private fun style(keep: (String) -> Boolean): String {
        val assets = InstrumentationRegistry.getInstrumentation().targetContext.assets
        val style = JSONObject(assets.open("givre-light.json").use { it.reader().readText() })
        val layers = style.getJSONArray("layers")
        val kept = JSONArray()
        for (index in 0 until layers.length()) {
            val layer = layers.getJSONObject(index)
            if (keep(layer.getString("type"))) {
                kept.put(layer)
            }
        }
        return style.put("layers", kept).toString()
    }

    /** [count] traced starts of the app with [style] in place of its asset. */
    private fun starts(
        name: String,
        count: Int,
        style: String?,
        lost: Long = 0,
        retries: Boolean = false,
        way: String = "lose",
        whole: Boolean = false,
    ): String {
        FirstFrames.style = style
        FirstFrames.retries = retries
        try {
            val wait = if (whole) 7_000L else WAIT
            return report(
                name,
                (1..count).map { start(it, true, onMain, lost, way, wait, whole) {} },
            )
        } finally {
            FirstFrames.style = null
            FirstFrames.retries = false
        }
    }

    @Test
    fun startsOfTheAppWhoseViewIsHeldCovered() {
        val name = "the app, its view held covered"
        fail(starts(name, VARIANT, null, lost = 60_000, way = "hold", whole = true))
    }

    @Test
    fun startsOfTheAppWhoseViewIsHeldCoveredAndThatAsksAgain() {
        val name = "the app, its view held covered, asking again"
        val asks = true
        fail(starts(name, VARIANT, null, lost = 60_000, retries = asks, way = "hold", whole = true))
    }

    @Test
    fun startsOfTheAppThatAsksAgainWatchedForSevenSeconds() {
        val name = "the app, asking again, its view left alone"
        fail(starts(name, VARIANT, null, retries = true, whole = true))
    }
}
