package io.github.quentingimenez.schuss.strings.colors

import io.github.quentingimenez.schuss.strings.windowColors
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import org.junit.jupiter.api.io.TempDir
import java.nio.file.Files
import java.nio.file.Path
import kotlin.io.path.exists
import kotlin.io.path.readText
import kotlin.io.path.writeText

class MainTest {
    private val tokens =
        """
        object SchussTokens {
            val givreLight = SchussPalette(
                bg = Color(0xffedf1f4),
            )
            val givreDark = SchussPalette(
                bg = Color(0xff000000),
            )
            val poudreuseLight = SchussPalette(
                bg = Color(0xffefeff4),
            )
        }
        """.trimIndent()

    @Test
    fun writesTheColoursOfLightAndDarkIntoDirectoriesItCreates(
        @TempDir dir: Path,
    ) {
        val input = dir.resolve("SchussTokens.kt")
        input.writeText(tokens)
        val light = dir.resolve("res/values/colors.xml")
        val dark = dir.resolve("res/values-night/colors.xml")
        // res/ and values-night/ exist, values/ does not.
        Files.createDirectories(dark.parent)
        dark.writeText("<resources/>\n")
        main(arrayOf(input.toString(), light.toString(), dark.toString()))
        assertEquals(windowColors(tokens, "givreLight"), light.readText())
        assertEquals(windowColors(tokens, "givreDark"), dark.readText())
    }

    @Test
    fun writesNothingWhenAColourIsRefusedOrTheArgumentsAreNotThree(
        @TempDir dir: Path,
    ) {
        val input = dir.resolve("SchussTokens.kt")
        input.writeText(tokens.replace("0xff000000", "0x000000"))
        val light = dir.resolve("values/colors.xml")
        val dark = dir.resolve("values-night/colors.xml")
        assertThrows<IllegalArgumentException> {
            main(arrayOf(input.toString(), light.toString(), dark.toString()))
        }
        assertFalse(light.exists())
        assertFalse(dark.exists())
        for (args in listOf(arrayOf(), arrayOf("a", "b"), arrayOf("a", "b", "c", "d"))) {
            val error = assertThrows<IllegalArgumentException> { main(args) }
            assertEquals(
                "usage: colors <SchussTokens.kt> <values/colors.xml> <values-night/colors.xml>",
                error.message,
            )
        }
    }
}
