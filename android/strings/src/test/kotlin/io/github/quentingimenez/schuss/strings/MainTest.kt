package io.github.quentingimenez.schuss.strings

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import org.junit.jupiter.api.io.TempDir
import java.nio.file.Path
import kotlin.io.path.exists
import kotlin.io.path.readText
import kotlin.io.path.writeText

class MainTest {
    private val texts = """{"app.name": "Schuss", "tracking.start": "Démarre l’enregistrement"}"""

    @Test
    fun writesTheResourcesOfTheFileIntoDirectoriesItCreates(
        @TempDir dir: Path,
    ) {
        val input = dir.resolve("fr.json")
        input.writeText(texts)
        val output = dir.resolve("res/values/strings.xml")
        main(arrayOf(input.toString(), output.toString()))
        assertEquals(androidStrings(texts), output.readText())
    }

    @Test
    fun replacesWhatAnEarlierBuildWrote(
        @TempDir dir: Path,
    ) {
        val input = dir.resolve("fr.json")
        input.writeText(texts)
        val output = dir.resolve("strings.xml")
        output.writeText("<resources><string name=\"old\">\"x\"</string></resources>\n")
        main(arrayOf(input.toString(), output.toString()))
        assertEquals(androidStrings(texts), output.readText())
    }

    @Test
    fun writesNothingWhenATextIsRefused(
        @TempDir dir: Path,
    ) {
        val input = dir.resolve("fr.json")
        input.writeText("""{"App.name": "Schuss"}""")
        val output = dir.resolve("values/strings.xml")
        assertThrows<IllegalArgumentException> {
            main(
                arrayOf(input.toString(), output.toString()),
            )
        }
        assertFalse(output.exists())
    }

    @Test
    fun needsTheTextsAndTheResourcesOnly() {
        for (args in listOf(
            arrayOf(),
            arrayOf("fr.json"),
            arrayOf("fr.json", "strings.xml", "x"),
        )) {
            val error = assertThrows<IllegalArgumentException> { main(args) }
            assertEquals("usage: strings <strings/fr.json> <values/strings.xml>", error.message)
        }
    }
}
