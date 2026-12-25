package io.github.quentingimenez.schuss

import android.os.Build
import android.os.SystemClock
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.JUnitCore
import org.junit.runner.Request
import org.junit.runner.Result
import org.junit.runner.RunWith
import org.junit.runners.Parameterized
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException

private val maplibre = MapLibreTest::class.java
private val targets =
    listOf(
        maplibre to
            "aMapWhoseActivityIsStoppedIsToldToFreeItsMemoryWhenTheSystemAsksTheAppToTrimIts",
        maplibre to "aMapWhoseActivityIsStoppedKeepsItsMemoryWhenTheAppOnlyLeavesTheScreen",
        maplibre to "aMapThatTheScreenHasDroppedIsNotToldToFreeItsMemory",
        maplibre to "aMapToldToTrimItsMemoryWhileItsActivityIsStoppedDrawsAgainOnceTheAppIsBack",
    )

private val started = SystemClock.uptimeMillis()

@Volatile private var hung = ""

/** One run of the test [name] of [test]: its message if red, or where it hangs after 40 s. */
private fun once(
    test: Class<*>,
    name: String,
): String {
    if (hung.isNotEmpty()) return "SKIPPED after a run that hung"
    if (SystemClock.uptimeMillis() - started > 9 * 60_000L) return "SKIPPED out of time"
    val from = SystemClock.uptimeMillis()
    var worker: Thread? = null
    val pool = Executors.newSingleThreadExecutor()
    val result =
        pool.submit<Result> {
            worker = Thread.currentThread()
            JUnitCore().run(Request.method(test, name))
        }
    val message =
        try {
            val done = result.get(40, TimeUnit.SECONDS)
            val first = done.failures.firstOrNull()
            if (first == null) "" else "RED " + first.message.orEmpty()
        } catch (_: TimeoutException) {
            val frames = worker?.stackTrace.orEmpty().take(14)
            val where = frames.joinToString(" < ") { "${it.methodName}:${it.lineNumber}" }
            hung = "HUNG in $name at $where"
            hung
        }
    return "$message (${SystemClock.uptimeMillis() - from} ms)"
}

/** What [times] runs of the test [name] of [test] give while the app does [sabotage]. */
private fun runs(
    sabotage: String,
    test: Class<*>,
    name: String,
    times: Int,
): String {
    Sabotage.which = sabotage
    Sabotage.bounded = true
    try {
        val results = (1..times).map { once(test, name) }
        val red = results.count { it.startsWith("RED") }
        val kind = if (sabotage.isEmpty()) "no sabotage" else sabotage
        val why = results.map { it.take(330) }
        return "$kind | ${test.simpleName}.$name | red $red of $times | $why"
    } finally {
        Sabotage.which = ""
        Sabotage.bounded = false
    }
}

private fun report(lines: List<String>): String =
    "DIAGNOSTIC API ${Build.VERSION.SDK_INT}\n" + lines.joinToString("\n")

/**
 * DIAGNOSTIC, never merged: runs the tests of the map on a device while the app does one thing
 * wrong on purpose, and says which fail. Its tests always fail: their message is the report.
 * One test for each thing done wrong: an app that stops names the one that stopped it.
 */
@RunWith(Parameterized::class)
class SabotageDiagnostic(
    private val sabotage: String,
    private val times: Int,
) {
    @Test
    fun againstEachTest() {
        fail(report(targets.map { (test, name) -> runs(sabotage, test, name, times) }))
    }

    companion object {
        @JvmStatic
        @Parameterized.Parameters(name = "{0} x{1}")
        fun sabotages(): List<Array<Any>> =
            listOf(
                arrayOf("", 5),
                arrayOf("makes its own view", 2),
                arrayOf("trim kept", 2),
                arrayOf("unheard once stopped", 2),
                arrayOf("every level frees", 2),
                arrayOf("heard once dropped", 2),
            )
    }
}
