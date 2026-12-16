package io.github.quentingimenez.schuss.strings

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

private const val HEADER =
    "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n" +
        "<!-- Generated from strings/fr.json by android/strings: do not edit. -->\n" +
        "<resources xmlns:tools=\"http://schemas.android.com/tools\" " +
        "tools:ignore=\"UnusedResources\" tools:locale=\"fr\">\n"

private const val FOOTER = "</resources>\n"

/** A key of the contract: lowercase words of letters, digits and underscores, joined by dots. */
private val KEY = Regex("[a-z][a-z0-9_]*(\\.[a-z][a-z0-9_]*)*")

/** The name of a variable, between braces in a text. */
private val VARIABLE = Regex("[a-z][a-z0-9_]*")

private const val HEX_DIGITS = "0123456789ABCDEF"

/**
 * The text of `values/strings.xml` for the texts of [json], strings/fr.json (contracts/README.md,
 * "Les textes"): one string resource for each text, in the order of the file. Throws an
 * [IllegalArgumentException] naming the key of a text the contract does not allow.
 */
fun androidStrings(json: String): String {
    val texts = Json.parseToJsonElement(json)
    if (texts !is JsonObject) {
        throw IllegalArgumentException("the texts are not a JSON object")
    }
    val keys = HashMap<String, String>()
    val resources = StringBuilder(HEADER)
    for ((key, value) in texts) {
        if (value !is JsonPrimitive || !value.isString) {
            throw IllegalArgumentException("the value of $key is not a text")
        }
        if (!KEY.matches(key)) {
            throw IllegalArgumentException("the key \"$key\" is not lowercase words joined by dots")
        }
        val name = key.replace('.', '_')
        val other = keys.put(name, key)
        if (other != null) {
            throw IllegalArgumentException("$other and $key are both the string resource $name")
        }
        resources.append(resource(key, name, value.content))
    }
    return resources.append(FOOTER).toString()
}

/**
 * The `<string>` element of the text of [key]: its value in double quotes, which keep its spaces
 * and its apostrophes, each variable an argument of `getString` in the order it first appears.
 * A text with a percent sign and no variable is not a format.
 */
private fun resource(
    key: String,
    name: String,
    text: String,
): String {
    val formatted = text.contains('{')
    val value = StringBuilder()
    val variables = ArrayList<String>()
    var at = 0
    while (at < text.length) {
        val character = text[at]
        if (character == '{') {
            val end = text.indexOf('}', at)
            val variable = if (end == -1) "" else text.subSequence(at + 1, end).toString()
            if (!VARIABLE.matches(variable)) {
                throw braces(key, text)
            }
            if (variable !in variables) {
                variables.add(variable)
            }
            value.append('%').append(variables.indexOf(variable) + 1).append("\$s")
            at = end + 1
            continue
        }
        if (character == '}') {
            throw braces(key, text)
        }
        if (Character.isISOControl(character) || character == '\u2028' || character == '\u2029') {
            throw IllegalArgumentException("the text of $key has the character ${code(character)}")
        }
        value.append(escaped(character, formatted))
        at += 1
    }
    val attribute = if (!formatted && text.contains('%')) " formatted=\"false\"" else ""
    return "    <string name=\"$name\"$attribute>\"$value\"</string>\n"
}

/** [character] as Unicode writes it: U+ and four hexadecimal digits. */
private fun code(character: Char): String {
    val code = StringBuilder("U+")
    var shift = 12
    while (shift >= 0) {
        code.append(HEX_DIGITS[(character.code shr shift) and 0xF])
        shift -= 4
    }
    return code.toString()
}

private fun braces(
    key: String,
    text: String,
) = IllegalArgumentException("the text of $key has a brace outside a variable: $text")

/** [character] in the value of a string resource: escaped for XML, then for aapt2. */
private fun escaped(
    character: Char,
    formatted: Boolean,
): String =
    when (character) {
        '\\' -> "\\\\"
        '"' -> "\\\""
        '&' -> "&amp;"
        '<' -> "&lt;"
        '>' -> "&gt;"
        '%' -> if (formatted) "%%" else "%"
        else -> character.toString()
    }
