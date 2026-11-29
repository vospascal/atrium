package atrium.app.control

import atrium.engine.UiException
import java.awt.event.KeyEvent

/** The keys by the names `ui.key` takes besides a single character. */
private val NamedKeys: Map<String, Pair<Int, Char>> = buildMap {
    put("escape", KeyEvent.VK_ESCAPE to KeyEvent.CHAR_UNDEFINED)
    put("esc", KeyEvent.VK_ESCAPE to KeyEvent.CHAR_UNDEFINED)
    put("enter", KeyEvent.VK_ENTER to '\n')
    put("return", KeyEvent.VK_ENTER to '\n')
    put("space", KeyEvent.VK_SPACE to ' ')
    put("tab", KeyEvent.VK_TAB to '\t')
    put("backspace", KeyEvent.VK_BACK_SPACE to '\b')
    put("delete", KeyEvent.VK_DELETE to KeyEvent.CHAR_UNDEFINED)
    put("arrowleft", KeyEvent.VK_LEFT to KeyEvent.CHAR_UNDEFINED)
    put("arrowright", KeyEvent.VK_RIGHT to KeyEvent.CHAR_UNDEFINED)
    put("arrowup", KeyEvent.VK_UP to KeyEvent.CHAR_UNDEFINED)
    put("arrowdown", KeyEvent.VK_DOWN to KeyEvent.CHAR_UNDEFINED)
    put("home", KeyEvent.VK_HOME to KeyEvent.CHAR_UNDEFINED)
    put("end", KeyEvent.VK_END to KeyEvent.CHAR_UNDEFINED)
    put("pageup", KeyEvent.VK_PAGE_UP to KeyEvent.CHAR_UNDEFINED)
    put("pagedown", KeyEvent.VK_PAGE_DOWN to KeyEvent.CHAR_UNDEFINED)
    for (number in 1..12) put("f$number", (KeyEvent.VK_F1 + number - 1) to KeyEvent.CHAR_UNDEFINED)
}

/** The names `ui.key` takes for each modifier. */
private val ModifierNames = mapOf(
    "meta" to KeyModifier.Meta,
    "cmd" to KeyModifier.Meta,
    "command" to KeyModifier.Meta,
    "shift" to KeyModifier.Shift,
    "alt" to KeyModifier.Alt,
    "option" to KeyModifier.Alt,
    "ctrl" to KeyModifier.Control,
    "control" to KeyModifier.Control,
)

/** The key [name] names with [modifiers] held: a key name (`Escape`, `ArrowLeft`, `Tab`, `F2`) or one character (`z`, `1`). */
internal fun keyActionOf(name: String, modifiers: Set<KeyModifier>): KeyAction {
    NamedKeys[name.lowercase()]?.let { (code, character) -> return KeyAction(code, character, modifiers) }
    if (name.length == 1) {
        val character = name.single()
        val code = KeyEvent.getExtendedKeyCodeForChar(character.code)
        if (code != KeyEvent.VK_UNDEFINED) {
            val typed = if (KeyModifier.Shift in modifiers) character.uppercaseChar() else character.lowercaseChar().takeIf { character.isLetter() } ?: character
            return KeyAction(code, typed, modifiers)
        }
    }
    throw UiException.Failed("`$name` is not a key I know: use one character (`z`, `1`) or one of ${NamedKeys.keys.sorted().joinToString(", ")}")
}

/** The modifiers [names] lists (`meta`, `shift`, `alt`, `ctrl`); one that is none of them is an error that says so. */
internal fun modifiersOf(names: List<String>): Set<KeyModifier> = names.mapTo(linkedSetOf()) { name ->
    ModifierNames[name.lowercase()] ?: throw UiException.Failed("`$name` is not a modifier: use meta, shift, alt or ctrl")
}
