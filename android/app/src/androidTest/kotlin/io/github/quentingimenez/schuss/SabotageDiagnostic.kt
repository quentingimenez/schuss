package io.github.quentingimenez.schuss

import android.os.Build
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.JUnitCore
import org.junit.runner.Request
import org.junit.runner.RunWith
import org.junit.runners.Parameterized

private val frames = FirstFramesTest::class.java
private val targets =
    listOf(
        frames to "aMapThatLoadsIsCoveredWithTheBaseColourOfTheMap",
        frames to "aMapWhoseViewIsUncoveredIsAskedForNothing",
        MapTest::class.java to "drawsTheMapOfGivreInTheSchemeOfTheSystemOnTheWholeScreen",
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

/**
 * DIAGNOSTIC, never merged: runs tests of the map on a device while the app does one thing wrong
 * on purpose, and says which fail. Its tests always fail: their message is the report.
 */
@RunWith(Parameterized::class)
class SabotageDiagnostic(
    private val sabotage: String,
    private val times: Int,
) {
    @Test
    fun againstEachTest() {
        val lines = targets.map { (test, name) -> runs(sabotage, test, name, times) }
        fail("DIAGNOSTIC API ${Build.VERSION.SDK_INT}\n" + lines.joinToString("\n"))
    }

    companion object {
        @JvmStatic
        @Parameterized.Parameters(name = "{0} x{1}")
        fun sabotages(): List<Array<Any>> =
            listOf(
                arrayOf("", 30),
                arrayOf("cover colour not asked", 5),
                arrayOf("another base", 5),
            )
    }
}
