package io.github.quentingimenez.schuss.strings

import java.io.File

/**
 * Writes the string resources of the texts of the file `args[0]` to the file `args[1]`, and
 * creates its directory. Writes nothing when a text is refused.
 */
fun main(args: Array<String>) {
    if (args.size != 2) {
        throw IllegalArgumentException("usage: strings <strings/fr.json> <values/strings.xml>")
    }
    val resources = androidStrings(File(args[0]).readText())
    val output = File(args[1]).absoluteFile
    output.parentFile.mkdirs()
    output.writeText(resources)
}
