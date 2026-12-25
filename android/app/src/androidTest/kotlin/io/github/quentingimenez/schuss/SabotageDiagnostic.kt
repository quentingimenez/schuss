package io.github.quentingimenez.schuss

import android.os.Build
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.JUnitCore
import org.junit.runner.Request
import org.junit.runner.RunWith
import org.junit.runners.Parameterized

private val maplibre = MapLibreTest::class.java
private val targets =
    listOf(
        maplibre to "freesTheMemoryOfTheMapWhenTheSystemRunsLow",
        maplibre to "freesTheMemoryOfTheMapWhenTheSystemAsksTheAppInTheBackgroundToTrimIts",
        maplibre to "leavesTheMapAloneWhenTheAppOnlyLeavesTheScreenOrTheConfigurationChanges",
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
        fail(report(targets.map { (test, name) -> runs(sabotage, test, name, times) }))
    }

    companion object {
        @JvmStatic
        @Parameterized.Parameters(name = "{0} x{1}")
        fun sabotages(): List<Array<Any>> =
            listOf(
                arrayOf("", 10),
                arrayOf("low memory kept", 3),
                arrayOf("trim kept", 3),
                arrayOf("every level frees", 3),
                arrayOf("configuration frees", 3),
            )
    }
}
