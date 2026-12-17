package io.github.quentingimenez.schuss.strings.colors

import io.github.quentingimenez.schuss.strings.windowColors
import java.io.File

/**
 * Writes the window colours of Givre from the tokens of the file `args[0]`: light to the file
 * `args[1]`, dark to the file `args[2]`, and creates their directories. Writes nothing when a
 * colour is refused.
 */
fun main(args: Array<String>) {
    if (args.size != 3) {
        throw IllegalArgumentException(
            "usage: colors <SchussTokens.kt> <values/colors.xml> <values-night/colors.xml>",
        )
    }
    val tokens = File(args[0]).readText()
    val light = windowColors(tokens, "givreLight")
    val dark = windowColors(tokens, "givreDark")
    write(File(args[1]), light)
    write(File(args[2]), dark)
}

private fun write(
    file: File,
    text: String,
) {
    val output = file.absoluteFile
    output.parentFile.mkdirs()
    output.writeText(text)
}
