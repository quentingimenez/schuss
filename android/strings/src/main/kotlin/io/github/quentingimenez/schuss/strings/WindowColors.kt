package io.github.quentingimenez.schuss.strings

private const val COLORS_HEADER =
    "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n" +
        "<!-- Generated from design/dist/SchussTokens.kt by android/strings: do not edit. -->\n" +
        "<resources>\n"

/** A colour of the tokens, `Color(0xAARRGGBB),`. */
private val COLOUR = Regex("Color\\(0x([0-9a-fA-F]{8})\\),")

/**
 * The text of `colors.xml` with the colour of the window under the views: `window_background`, the
 * `bg` of [palette] in [tokens], the text of design/dist/SchussTokens.kt. Throws an
 * [IllegalArgumentException] when the palette or its `bg` is missing or unreadable.
 */
fun windowColors(
    tokens: String,
    palette: String,
): String {
    val lines = tokens.lines()
    val start = lines.indexOf("    val $palette = SchussPalette(")
    if (start == -1) {
        throw IllegalArgumentException("SchussTokens.kt has no palette $palette")
    }
    var at = start + 1
    while (at < lines.size && lines[at] != "    )") {
        val line = lines[at]
        if (line.startsWith("        bg = ")) {
            val value = line.removePrefix("        bg = ")
            val colour =
                COLOUR.matchEntire(value)
                    ?: throw IllegalArgumentException(
                        "the bg of $palette is not a colour 0xAARRGGBB: $value",
                    )
            // As the tokens write it: Android reads the digits in either case.
            val argb = colour.groupValues[1]
            val color = "    <color name=\"window_background\">#$argb</color>\n"
            return "$COLORS_HEADER$color</resources>\n"
        }
        at += 1
    }
    throw IllegalArgumentException("the palette $palette has no bg")
}
