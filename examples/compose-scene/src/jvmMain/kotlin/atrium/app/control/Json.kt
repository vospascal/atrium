package atrium.app.control

/*
 * The control channel speaks JSON text, and the app has no JSON library: the requests are small
 * objects and the replies small trees, so this reads and writes only what they hold. A value is a
 * `Map<String, Any?>`, a `List<Any?>`, a `String`, a `Double`, a `Boolean` or null.
 */

/** Read [text] as one JSON value; throws [IllegalArgumentException] saying where it went wrong. */
internal fun parseJson(text: String): Any? {
    val reader = JsonReader(text)
    val value = reader.value()
    reader.skipSpace()
    require(reader.atEnd()) { "unexpected ${reader.peekDescription()} after the value, at ${reader.position}" }
    return value
}

private class JsonReader(private val text: String) {
    var position = 0
        private set

    fun atEnd() = position >= text.length

    fun peekDescription() = if (atEnd()) "end" else "`${text[position]}`"

    fun skipSpace() {
        while (position < text.length && text[position].isWhitespace()) position++
    }

    fun value(): Any? {
        skipSpace()
        require(!atEnd()) { "the text ends where a value was expected" }
        return when (val next = text[position]) {
            '{' -> obj()
            '[' -> array()
            '"' -> string()
            't' -> literal("true", true)
            'f' -> literal("false", false)
            'n' -> literal("null", null)
            else -> if (next == '-' || next.isDigit()) number() else throw IllegalArgumentException("unexpected `$next` at $position")
        }
    }

    private fun literal(word: String, value: Any?): Any? {
        require(text.startsWith(word, position)) { "unexpected text at $position" }
        position += word.length
        return value
    }

    private fun number(): Double {
        val start = position
        while (position < text.length && (text[position].isDigit() || text[position] in "+-.eE")) position++
        return text.substring(start, position).toDoubleOrNull() ?: throw IllegalArgumentException("not a number at $start")
    }

    private fun string(): String {
        position++
        val out = StringBuilder()
        while (true) {
            require(!atEnd()) { "a string is not closed" }
            when (val character = text[position++]) {
                '"' -> return out.toString()
                '\\' -> {
                    require(!atEnd()) { "a string is not closed" }
                    when (val escaped = text[position++]) {
                        'n' -> out.append('\n')
                        't' -> out.append('\t')
                        'r' -> out.append('\r')
                        'b' -> out.append('\b')
                        'f' -> out.append('\u000C')
                        'u' -> {
                            require(position + 4 <= text.length) { "a \\u escape is cut short" }
                            out.append(text.substring(position, position + 4).toInt(16).toChar())
                            position += 4
                        }
                        else -> out.append(escaped)
                    }
                }
                else -> out.append(character)
            }
        }
    }

    private fun array(): List<Any?> {
        position++
        val items = mutableListOf<Any?>()
        skipSpace()
        if (peek() == ']') {
            position++
            return items
        }
        while (true) {
            items += value()
            skipSpace()
            when (next()) {
                ',' -> continue
                ']' -> return items
                else -> throw IllegalArgumentException("expected `,` or `]` at ${position - 1}")
            }
        }
    }

    private fun obj(): Map<String, Any?> {
        position++
        val entries = linkedMapOf<String, Any?>()
        skipSpace()
        if (peek() == '}') {
            position++
            return entries
        }
        while (true) {
            skipSpace()
            require(peek() == '"') { "expected a key at $position" }
            val key = string()
            skipSpace()
            require(next() == ':') { "expected `:` at ${position - 1}" }
            entries[key] = value()
            skipSpace()
            when (next()) {
                ',' -> continue
                '}' -> return entries
                else -> throw IllegalArgumentException("expected `,` or `}` at ${position - 1}")
            }
        }
    }

    private fun peek(): Char? = text.getOrNull(position)

    private fun next(): Char? = text.getOrNull(position)?.also { position++ }
}

/** [value] as JSON text: maps, lists, strings, numbers, booleans and null; a whole number has no fraction. */
internal fun writeJson(value: Any?): String = StringBuilder().also { write(it, value) }.toString()

private fun write(out: StringBuilder, value: Any?) {
    when (value) {
        null -> out.append("null")
        is Boolean -> out.append(value)
        is Int, is Long -> out.append(value)
        is Number -> {
            val number = value.toDouble()
            when {
                !number.isFinite() -> out.append("null")
                number == Math.rint(number) && Math.abs(number) < 1e15 -> out.append(number.toLong())
                else -> out.append(number)
            }
        }
        is String -> quote(out, value)
        is Map<*, *> -> {
            out.append('{')
            var first = true
            for ((key, item) in value) {
                if (!first) out.append(',')
                first = false
                quote(out, key.toString())
                out.append(':')
                write(out, item)
            }
            out.append('}')
        }
        is Iterable<*> -> {
            out.append('[')
            var first = true
            for (item in value) {
                if (!first) out.append(',')
                first = false
                write(out, item)
            }
            out.append(']')
        }
        else -> quote(out, value.toString())
    }
}

private fun quote(out: StringBuilder, text: String) {
    out.append('"')
    for (character in text) {
        when {
            character == '"' -> out.append("\\\"")
            character == '\\' -> out.append("\\\\")
            character == '\n' -> out.append("\\n")
            character == '\r' -> out.append("\\r")
            character == '\t' -> out.append("\\t")
            character < ' ' -> out.append("\\u%04x".format(character.code))
            else -> out.append(character)
        }
    }
    out.append('"')
}
