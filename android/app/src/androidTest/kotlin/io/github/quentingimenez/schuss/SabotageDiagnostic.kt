package io.github.quentingimenez.schuss

import android.os.Build
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.JUnitCore
import org.junit.runner.Request
import org.junit.runner.RunWith
import org.junit.runners.Parameterized

private val frames = FirstFramesTest::class.java
private val map = MapTest::class.java
private val targets =
    listOf(
        frames to "aMapWhoseViewStaysCoveredIsAskedForFrames",
        frames to "aMapWhoseViewStaysCoveredIsAskedForNothingAfterTheLastFrame",
        frames to "aMapWhoseViewIsUncoveredIsAskedForNothing",
        map to "drawsTheMapOfGivreInTheSchemeOfTheSystemOnTheWholeScreen",
    )

/** What [times] runs of the test [name] of [test] give while the app does [sabotage]. */
private fun runs(
    sabotage: String,
    test: Class<*>,
    name: String,
    times: Int,
): String {
    Sabotage.which = sabotage
    try {
        val results = (1..times).map { JUnitCore().run(Request.method(test, name)) }
        val red = results.filter { !it.wasSuccessful() }
        val first = red.map { it.failures.first() }
        val messages = first.map { it.message.orEmpty() }
        val why = messages.map { it.take(110) }.distinct()
        val kind = if (sabotage.isEmpty()) "no sabotage" else sabotage
        return "$kind | ${test.simpleName}.$name | red ${red.size} of $times | $why"
    } finally {
        Sabotage.which = ""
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
        val of =
            when {
                sabotage.isEmpty() -> listOf(10, 10, 30, 30)
                times == 30 -> listOf(30)
                else -> List(targets.size) { times }
            }
        fail(report(targets.zip(of).map { (t, n) -> runs(sabotage, t.first, t.second, n) }))
    }

    companion object {
        @JvmStatic
        @Parameterized.Parameters(name = "{0} x{1}")
        fun sabotages(): List<Array<Any>> =
            listOf(
                arrayOf("", 0),
                arrayOf("STYLE_LOADED not told", 2),
                arrayOf("STYLE_LOADED not told", 30),
                arrayOf("STARTED not told", 2),
                arrayOf("ATTACHED not told", 2),
                arrayOf("STOPPED not told", 2),
                arrayOf("DETACHED not told", 2),
                arrayOf("WOKEN not told", 2),
                arrayOf("never comes back", 2),
                arrayOf("cover ignored", 2),
                arrayOf("another style", 2),
                arrayOf("cover kept", 2),
                arrayOf("answer ignored", 2),
            )
    }
}
