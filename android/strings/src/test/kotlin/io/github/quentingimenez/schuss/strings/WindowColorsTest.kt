package io.github.quentingimenez.schuss.strings

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows

class WindowColorsTest {
    /** Tokens as design/dist/SchussTokens.kt writes them, with neighbours that end with `bg`. */
    private val tokens =
        """
        object SchussTokens {
            val givreDark = SchussPalette(
                bg = Color(0xff000000),
                sosBg = Color(0xffff3b30),
            )

            val givreLight = SchussPalette(
                poiBg = Color(0xff123456),
                bg = Color(0xffedf1f4),
                bannerBg = Color(0xff0a1620),
            )
        }
        """.trimIndent()

    private val header =
        "Generated from design/dist/SchussTokens.kt by android/strings: do not edit."

    private fun colors(value: String) =
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n" +
            "<!-- $header -->\n" +
            "<resources>\n" +
            "    <color name=\"window_background\">$value</color>\n" +
            "</resources>\n"

    @Test
    fun theWindowTakesTheBackgroundOfItsPalette() {
        assertEquals(colors("#ffedf1f4"), windowColors(tokens, "givreLight"))
        assertEquals(colors("#ff000000"), windowColors(tokens, "givreDark"))
        // The digits are kept as the tokens write them.
        val upper = tokens.replace("ffedf1f4", "FFEDF1F4")
        assertEquals(colors("#FFEDF1F4"), windowColors(upper, "givreLight"))
    }

    @Test
    fun aPaletteOrABackgroundThatIsMissingOrUnreadableIsRefused() {
        val cases =
            listOf(
                Triple(tokens, "poudreuseLight", "SchussTokens.kt has no palette poudreuseLight"),
                Triple(tokens, "givre", "SchussTokens.kt has no palette givre"),
                Triple(
                    tokens.replace("    bg = Color(0xffedf1f4),\n", ""),
                    "givreLight",
                    "the palette givreLight has no bg",
                ),
                // The palette ends before a bg: the bg of the next palette is not its own.
                Triple(
                    tokens.replace("    bg = Color(0xff000000),\n", ""),
                    "givreDark",
                    "the palette givreDark has no bg",
                ),
                // A file cut inside the palette, before its bg.
                Triple(
                    tokens.substringBefore("        bg = Color(0xffedf1f4)"),
                    "givreLight",
                    "the palette givreLight has no bg",
                ),
                Triple(
                    tokens.replace("0xffedf1f4", "0xedf1f4"),
                    "givreLight",
                    "the bg of givreLight is not a colour 0xAARRGGBB: Color(0xedf1f4),",
                ),
                Triple(
                    tokens.replace("0xffedf1f4", "0xffedf1fg"),
                    "givreLight",
                    "the bg of givreLight is not a colour 0xAARRGGBB: Color(0xffedf1fg),",
                ),
            )
        for ((text, palette, message) in cases) {
            val error = assertThrows<IllegalArgumentException> { windowColors(text, palette) }
            assertEquals(message, error.message)
        }
    }

    @Test
    fun theBackgroundOfAnotherPaletteOrAnotherColourIsNeverTaken() {
        // givreDark comes first and has its own bg; poiBg comes first in givreLight.
        val light = windowColors(tokens, "givreLight")
        assertFalse(light.contains("#ff000000"))
        assertFalse(light.contains("#ff123456"))
        val swapped = tokens.replace("val givreDark", "val other")
        assertEquals(colors("#ffedf1f4"), windowColors(swapped, "givreLight"))
    }
}
