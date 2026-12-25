package io.github.quentingimenez.schuss.core

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive
import java.io.IOException

/**
 * Where MapLibre finds the glyphs of the app: in its assets, at the path that the styles of
 * style/dist name, never on the network.
 */
const val GLYPHS = "asset://glyphs/{fontstack}/{range}.pbf"

/** What the credit of the map opens: the licence that the sources of the styles credit. */
const val LICENCE = "https://www.openstreetmap.org/copyright"

/** The file of style/dist that draws the map in [appearance]. */
fun styleFile(appearance: Appearance): String =
    "${appearance.theme.token}-${appearance.scheme.token}.json"

/**
 * [style], the text of a style of style/dist, with [glyphs] as the address of its glyphs
 * (docs/decisions/0016-style-de-carte.md). Nothing else of the style changes. A text that is no
 * style is refused with an [IllegalArgumentException]: one that is no JSON object, or whose
 * objects name a key twice, of which MapLibre and this function would not read the same one. The
 * style is written by `toString`, which keeps each number as the style spells it.
 */
fun withGlyphs(
    style: String,
    glyphs: String,
): String {
    val root = Json.parseToJsonElement(style)
    if (root !is JsonObject || !isSpelledAsJson(root) || namesAKeyTwice(style)) {
        throw IllegalArgumentException("a style is a JSON object, with each key once")
    }
    return JsonObject(root + ("glyphs" to JsonPrimitive(glyphs))).toString()
}

/**
 * The style that the map loads: what [read] gives, the text of a file of style/dist, with the
 * glyphs of the app. Null when the file cannot be read or holds no style: the map has failed.
 */
fun styleToLoad(read: () -> String): String? =
    try {
        withGlyphs(read(), GLYPHS)
    } catch (_: IOException) {
        null
    } catch (_: IllegalArgumentException) {
        null
    }

/** A number of JSON, or one of its three words. */
private val LITERAL = Regex("""-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?|true|false|null""")

/**
 * Whether each value of [element] that is no string is a number, `true`, `false` or `null`, as
 * JSON spells them: kotlinx.serialization reads any text without quotes as a value.
 */
private fun isSpelledAsJson(element: JsonElement): Boolean {
    if (element is JsonPrimitive) {
        return element.isString || LITERAL.matches(element.content)
    }
    // An object or an array: each of its values.
    val values = if (element is JsonObject) element.values else element.jsonArray
    for (value in values) {
        if (!isSpelledAsJson(value)) {
            return false
        }
    }
    return true
}

/** A string of JSON, with the colon that makes it a key, or what opens or closes a value. */
private val TOKEN = Regex(""""(?:[^"\\]|\\.)*"(\s*:)?|[{}\[\]]""")

/**
 * Whether an object of [json], a JSON text, has two members with the same key, whatever their
 * spelling: kotlinx.serialization keeps the last one and says nothing.
 */
private fun namesAKeyTwice(json: String): Boolean {
    // The keys read so far of each object, and of each array, which has none, that is still open.
    val open = ArrayDeque<MutableSet<String>>()
    for (token in TOKEN.findAll(json)) {
        val text = token.value
        if (text == "{" || text == "[") {
            open.addLast(mutableSetOf())
        } else if (text == "}" || text == "]") {
            open.removeLast()
        } else if (token.groupValues[1].isNotEmpty()) {
            val key = Json.parseToJsonElement(text.substringBeforeLast('"') + '"')
            if (!open.last().add(key.jsonPrimitive.content)) {
                return true
            }
        }
    }
    return false
}
