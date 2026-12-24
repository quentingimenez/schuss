package io.github.quentingimenez.schuss.core

/** A number, a boolean or the null of a JSON text, by its spelling. */
data class Literal(
    val spelling: String,
)

/**
 * The value of the JSON [text], for the tests of a module that has no library to read JSON: an
 * object as a map, an array as a list, a string as a String, anything else as a [Literal]. A
 * text that is not one JSON value, and nothing more, throws.
 */
fun readJson(text: String): Any {
    val reader = JsonReader(text)
    val value = reader.value()
    check(reader.rest().isBlank()) { "text after the JSON value: ${reader.rest()}" }
    return value
}

private val LITERAL = Regex("""-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?|true|false|null""")

private class JsonReader(
    private val text: String,
) {
    private var at = 0

    fun rest(): String = text.substring(at)

    /** The next character that is no blank, which stays to read. */
    private fun peek(): Char {
        while (at < text.length && text[at] in " \t\r\n") {
            at += 1
        }
        check(at < text.length) { "the JSON text ends too soon" }
        return text[at]
    }

    private fun take(expected: Char) {
        check(peek() == expected) { "expected $expected at $at: ${rest()}" }
        at += 1
    }

    /** Reads what an object or an array holds up to [close], each item with [item]. */
    private fun items(
        close: Char,
        item: () -> Unit,
    ) {
        at += 1
        if (peek() != close) {
            item()
            while (peek() == ',') {
                at += 1
                item()
            }
        }
        take(close)
    }

    fun value(): Any =
        when (peek()) {
            '{' -> members()
            '[' -> list()
            '"' -> string()
            else -> literal()
        }

    private fun members(): Map<String, Any> {
        val members = LinkedHashMap<String, Any>()
        items('}') {
            val key = string()
            take(':')
            check(members.put(key, value()) == null) { "the key $key comes twice" }
        }
        return members
    }

    private fun list(): List<Any> {
        val list = ArrayList<Any>()
        items(']') { list += value() }
        return list
    }

    private fun literal(): Literal {
        val spelling = LITERAL.matchAt(text, at) ?: error("no JSON value at $at: ${rest()}")
        at += spelling.value.length
        return Literal(spelling.value)
    }

    private fun string(): String {
        take('"')
        val content = StringBuilder()
        while (text[at] != '"') {
            check(text[at] >= ' ') { "a control character in a string, at $at" }
            if (text[at] != '\\') {
                content.append(text[at])
            } else if (text[at + 1] == 'u') {
                content.append(text.substring(at + 2, at + 6).toInt(16).toChar())
                at += 5
            } else {
                val escape = "\"\\/bfnrt".indexOf(text[at + 1])
                check(escape >= 0) { "no such escape, at $at" }
                content.append("\"\\/\b\u000C\n\r\t"[escape])
                at += 1
            }
            at += 1
        }
        at += 1
        return content.toString()
    }
}
