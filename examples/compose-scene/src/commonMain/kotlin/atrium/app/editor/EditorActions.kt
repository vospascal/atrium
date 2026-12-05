package atrium.app.editor

import androidx.compose.ui.input.key.Key
import atrium.app.ui.PanelSide
import atrium.engine.Availability

/*
 * What the editor can do by name: one list, read by the key handler (which action does this key press
 * mean) and by the command palette (what is there, and what does it say about itself), so a shortcut
 * and its palette row cannot disagree. Nothing here draws or touches the engine; the callbacks come in.
 */

/**
 * A key with ⌘ (Ctrl off macOS) held, or a bare key when [command] is false. [keyLabel] is how it is
 * written, as the rest of the app writes shortcuts: "⌘S", "⇧⌘S", "Space".
 */
internal data class Shortcut(val key: Key, val keyLabel: String, val command: Boolean = true, val shift: Boolean = false) {
    /** "⇧⌘S": Shift, then ⌘, then the key. */
    val text: String get() = (if (shift) "⇧" else "") + (if (command) "⌘" else "") + keyLabel

    /**
     * Whether pressing [pressed] with [commandHeld] and [shiftHeld] is this shortcut. A ⌘ shortcut takes
     * Shift exactly (⌘Z undoes, ⇧⌘Z redoes); a bare key ignores Shift, as Tab and Space always have.
     */
    fun matches(pressed: Key, commandHeld: Boolean, shiftHeld: Boolean): Boolean =
        pressed == key && commandHeld == command && (!command || shiftHeld == shift)
}

/** Every shortcut the editor answers to, in one place. */
internal object Shortcuts {
    val Palette = Shortcut(Key.K, "K")
    val Save = Shortcut(Key.S, "S")
    val SaveAs = Shortcut(Key.S, "S", shift = true)
    val Open = Shortcut(Key.O, "O")
    val Undo = Shortcut(Key.Z, "Z")
    val Redo = Shortcut(Key.Z, "Z", shift = true)
    val RedoToo = Shortcut(Key.Y, "Y")
    val Duplicate = Shortcut(Key.D, "D")
    val PlayPause = Shortcut(Key.Spacebar, "Space", command = false)
    val TogglePanels = Shortcut(Key.Tab, "Tab", command = false)
}

/**
 * One thing the editor can do. [shortcuts] are the keys that do it (the first is the one written);
 * when it cannot be done now, [enabled] is false and [reason] says why, in the words the app already
 * shows for it. [run] does it.
 */
internal class EditorAction(
    val id: String,
    val label: String,
    val shortcuts: List<Shortcut> = emptyList(),
    val enabled: Boolean = true,
    val reason: String? = null,
    val run: () -> Unit,
) {
    /** The shortcut written beside the label. */
    val shortcut: Shortcut? get() = shortcuts.firstOrNull()

    /** What anything reading the window calls the action's palette row: the label, with its shortcut in brackets. */
    val rowName: String get() = shortcut?.let { "$label (${it.text})" } ?: label
}

/** What each action does; the editor says what happens, and the list only names it. */
internal class EditorHandlers(
    val save: () -> Unit,
    val saveAs: () -> Unit,
    val open: () -> Unit,
    val undo: () -> Unit,
    val redo: () -> Unit,
    val duplicate: () -> Unit,
    val playPause: () -> Unit,
    val togglePanels: () -> Unit,
    val toggleLeft: () -> Unit,
    val toggleBottom: () -> Unit,
    val toggleRight: () -> Unit,
    val showBottomTab: (BottomTab) -> Unit,
    val hearWhole: () -> Unit,
    val back: () -> Unit,
)

/** Whether each action that can be refused can run now, as the engine or the layout says. */
internal class EditorGates(
    val undo: Availability,
    val redo: Availability,
    val duplicate: Availability,
    /** The three panels' own toggles and the bottom panel's tabs only exist in a window wide enough for the panels. */
    val wide: Boolean,
    val bottomShown: Boolean,
    /** Whether only part of the scene is heard now, which is when there is a whole to go back to. */
    val hearingPart: Boolean,
)

internal const val NarrowReason = "The window is too narrow for the panels"
internal const val NothingSelectedReason = "Select a sound first"
internal const val HearingWholeReason = "The whole scene is already heard"

/**
 * The editor's actions in the order the palette lists them: those of the top bar (file, history,
 * transport, panels) and, after them, the bottom panel's tabs. An action that takes a parameter or
 * needs a pointer is not here.
 */
internal fun editorActions(handlers: EditorHandlers, gates: EditorGates): List<EditorAction> {
    fun panelToggle(id: String, panelName: String, toggle: () -> Unit) = EditorAction(
        id, "Show/hide ${panelName.lowercase()}",
        enabled = gates.wide, reason = if (gates.wide) null else NarrowReason, run = toggle,
    )

    fun bottomTab(tab: BottomTab): EditorAction {
        val reason = when {
            !gates.wide -> NarrowReason
            !gates.bottomShown -> "The tracks panel is hidden"
            else -> null
        }
        return EditorAction("bottom-tab-${tab.name.lowercase()}", "Show ${tab.name} tab", enabled = reason == null, reason = reason, run = { handlers.showBottomTab(tab) })
    }

    return buildList {
        add(EditorAction("save", "Save", listOf(Shortcuts.Save), run = handlers.save))
        add(EditorAction("save-as", "Save as…", listOf(Shortcuts.SaveAs), run = handlers.saveAs))
        add(EditorAction("open", "Open…", listOf(Shortcuts.Open), run = handlers.open))
        add(EditorAction("undo", "Undo", listOf(Shortcuts.Undo), gates.undo.enabled, gates.undo.reason, handlers.undo))
        add(EditorAction("redo", "Redo", listOf(Shortcuts.Redo, Shortcuts.RedoToo), gates.redo.enabled, gates.redo.reason, handlers.redo))
        add(EditorAction("duplicate", "Duplicate", listOf(Shortcuts.Duplicate), gates.duplicate.enabled, gates.duplicate.reason, handlers.duplicate))
        add(EditorAction("play-pause", "Play/Pause", listOf(Shortcuts.PlayPause), run = handlers.playPause))
        add(EditorAction("toggle-panels", "Show/hide panels", listOf(Shortcuts.TogglePanels), run = handlers.togglePanels))
        add(panelToggle("toggle-left", PanelSide.Left.panelName, handlers.toggleLeft))
        add(panelToggle("toggle-bottom", PanelSide.Bottom.panelName, handlers.toggleBottom))
        add(panelToggle("toggle-right", PanelSide.Right.panelName, handlers.toggleRight))
        BottomTab.entries.forEach { add(bottomTab(it)) }
        add(
            EditorAction(
                "hear-whole", "Hear the whole scene",
                enabled = gates.hearingPart, reason = if (gates.hearingPart) null else HearingWholeReason, run = handlers.hearWhole,
            ),
        )
        add(EditorAction("back", "Back to player", run = handlers.back))
    }
}

/** The action a key press means, or null: the first whose shortcut it is. */
internal fun actionForKey(actions: List<EditorAction>, key: Key, commandHeld: Boolean, shiftHeld: Boolean): EditorAction? =
    actions.firstOrNull { action -> action.shortcuts.any { it.matches(key, commandHeld, shiftHeld) } }

/** The words of [text]: runs of letters and digits, in lower case. "Show/hide panels" is show, hide, panels. */
private fun words(text: String): List<String> {
    val found = mutableListOf<String>()
    val current = StringBuilder()
    for (character in text.lowercase()) {
        if (character.isLetterOrDigit()) {
            current.append(character)
        } else if (current.isNotEmpty()) {
            found += current.toString()
            current.clear()
        }
    }
    if (current.isNotEmpty()) found += current.toString()
    return found
}

/**
 * Whether [label] answers [query]. Case does not matter. Each word of the query must start a word of
 * the label ("sav as" finds "Save as…", "pan" finds "Show/hide panels"); and when some word does not,
 * the query's letters taken together may still be scattered through the label in order ("svs" finds
 * "Save as…"). An empty query, or one with no letters or digits, answers every label.
 */
internal fun matchesQuery(label: String, query: String): Boolean {
    val wanted = words(query)
    if (wanted.isEmpty()) return true
    val present = words(label)
    if (wanted.all { word -> present.any { it.startsWith(word) } }) return true
    val letters = present.joinToString("")
    var at = 0
    for (letter in wanted.joinToString("")) {
        at = letters.indexOf(letter, at) + 1
        if (at == 0) return false
    }
    return true
}

/** The [actions] that answer [query], in the order they were given: the list is fixed, typing only takes things out. */
internal fun filterActions(actions: List<EditorAction>, query: String): List<EditorAction> =
    actions.filter { matchesQuery(it.label, query) }

/** The row [step] rows from [current] among [count], wrapping round at either end; 0 when there are none. */
internal fun nextHighlight(current: Int, count: Int, step: Int): Int =
    if (count <= 0) 0 else ((current + step) % count + count) % count

/** The first row that can run, which is where the highlight starts; the first row when none can. */
internal fun firstEnabled(actions: List<EditorAction>): Int = actions.indexOfFirst { it.enabled }.coerceAtLeast(0)
