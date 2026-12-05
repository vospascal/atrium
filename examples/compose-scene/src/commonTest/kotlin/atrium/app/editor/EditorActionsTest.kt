package atrium.app.editor

import androidx.compose.ui.input.key.Key
import atrium.engine.Availability
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The editor's list of actions: which key means which, what the palette's filter keeps, and what it says of an action that cannot run. */
class EditorActionsTest {
    private val ran = mutableListOf<String>()

    private fun handlers() = EditorHandlers(
        save = { ran += "save" }, saveAs = { ran += "save-as" }, open = { ran += "open" },
        undo = { ran += "undo" }, redo = { ran += "redo" }, duplicate = { ran += "duplicate" },
        playPause = { ran += "play-pause" }, togglePanels = { ran += "toggle-panels" },
        toggleLeft = { ran += "left" }, toggleBottom = { ran += "bottom" }, toggleRight = { ran += "right" },
        showBottomTab = { ran += "tab-${it.name}" }, hearWhole = { ran += "whole" }, back = { ran += "back" },
    )

    private fun gates(
        undo: Availability = Availability(true, null),
        redo: Availability = Availability(true, null),
        duplicate: Availability = Availability(true, null),
        wide: Boolean = true,
        bottomShown: Boolean = true,
        hearingPart: Boolean = true,
    ) = EditorGates(undo, redo, duplicate, wide, bottomShown, hearingPart)

    private fun actions(gates: EditorGates = gates()) = editorActions(handlers(), gates)

    private fun labels(query: String, list: List<EditorAction> = actions()) = filterActions(list, query).map { it.label }

    /** The palette lists them in this order, whatever can run. */
    @Test
    fun theActionsAreInAFixedOrder() {
        val expected = listOf(
            "Save", "Save as…", "Open…", "Undo", "Redo", "Duplicate", "Play/Pause", "Show/hide panels",
            "Show/hide layers panel", "Show/hide tracks panel", "Show/hide inspector panel",
            "Show Tracks tab", "Show Analysis tab", "Show Lab tab", "Show Mixer tab",
            "Hear the whole scene", "Back to player",
        )
        assertEquals(expected, actions().map { it.label })
        assertEquals(expected, actions(gates(wide = false, undo = Availability(false, "there is nothing to undo"))).map { it.label })
    }

    @Test
    fun everyActionHasAnIdOfItsOwnAndARowNameOfItsOwn() {
        val list = actions()
        assertEquals(list.size, list.map { it.id }.toSet().size)
        assertEquals(list.size, list.map { it.rowName }.toSet().size)
    }

    /** The shortcut is written as the app writes it: ⇧ before ⌘ before the key; Space and Tab as words. */
    @Test
    fun shortcutsAreWrittenAsTheAppWritesThem() {
        val written = actions().filter { it.shortcut != null }.associate { it.label to it.shortcut!!.text }
        assertEquals(
            mapOf(
                "Save" to "⌘S", "Save as…" to "⇧⌘S", "Open…" to "⌘O", "Undo" to "⌘Z", "Redo" to "⇧⌘Z",
                "Duplicate" to "⌘D", "Play/Pause" to "Space", "Show/hide panels" to "Tab",
            ),
            written,
        )
        assertEquals("Save as… (⇧⌘S)", actions().first { it.id == "save-as" }.rowName)
        assertEquals("Show Mixer tab", actions().first { it.id == "bottom-tab-mixer" }.rowName)
    }

    /** Every key the editor takes is one of the list's: this is the only place a key is turned into an action. */
    @Test
    fun eachShortcutOfTheEditorMeansItsAction() {
        val list = actions()
        fun pressed(key: Key, command: Boolean = true, shift: Boolean = false) = actionForKey(list, key, command, shift)?.id
        assertEquals("save", pressed(Key.S))
        assertEquals("save-as", pressed(Key.S, shift = true))
        assertEquals("open", pressed(Key.O))
        assertEquals("undo", pressed(Key.Z))
        assertEquals("redo", pressed(Key.Z, shift = true))
        assertEquals("redo", pressed(Key.Y))
        assertEquals("duplicate", pressed(Key.D))
        assertEquals("play-pause", pressed(Key.Spacebar, command = false))
        assertEquals("toggle-panels", pressed(Key.Tab, command = false))
        // Shift changes nothing for a bare key (it never did), and a bare S or Z is not a command.
        assertEquals("toggle-panels", pressed(Key.Tab, command = false, shift = true))
        assertNull(pressed(Key.S, command = false))
        assertNull(pressed(Key.Z, command = false))
        // The palette's own key is not an action of the list: it opens the list.
        assertNull(pressed(Key.K))
    }

    /** Two actions answering one key would make the first win silently, and the palette write a key that does something else. */
    @Test
    fun noKeyMeansTwoActions() {
        val list = actions()
        for (action in list) for (shortcut in action.shortcuts) {
            val meant = list.filter { other -> other.shortcuts.any { it.matches(shortcut.key, shortcut.command, shortcut.shift) } }
            assertEquals(listOf(action.id), meant.map { it.id }, "${shortcut.text} means ${meant.map { it.id }}")
        }
        val keys = list.flatMap { it.shortcuts }
        assertFalse(Shortcuts.Palette in keys)
        assertEquals(keys.size, keys.toSet().size)
    }

    @Test
    fun anActionRunsWhatTheEditorGaveIt() {
        actions().first { it.id == "undo" }.run()
        actions().first { it.id == "bottom-tab-lab" }.run()
        assertEquals(listOf("undo", "tab-Lab"), ran)
    }

    @Test
    fun anActionThatCannotRunSaysWhyInTheEnginesWords() {
        val list = actions(gates(undo = Availability(false, "there is nothing to undo"), redo = Availability(false, "there is nothing to redo"), duplicate = Availability(false, NothingSelectedReason), hearingPart = false))
        val undo = list.first { it.id == "undo" }
        assertFalse(undo.enabled)
        assertEquals("there is nothing to undo", undo.reason)
        assertEquals("there is nothing to redo", list.first { it.id == "redo" }.reason)
        assertEquals(NothingSelectedReason, list.first { it.id == "duplicate" }.reason)
        assertEquals(HearingWholeReason, list.first { it.id == "hear-whole" }.reason)
        // Save, Open and the rest need nothing.
        assertTrue(list.first { it.id == "save" }.enabled && list.first { it.id == "save" }.reason == null)
    }

    @Test
    fun thePanelsAndTheirTabsWaitForAWideWindowAndAShownBottomPanel() {
        val narrow = actions(gates(wide = false))
        for (id in listOf("toggle-left", "toggle-bottom", "toggle-right", "bottom-tab-tracks", "bottom-tab-mixer")) {
            val action = narrow.first { it.id == id }
            assertFalse(action.enabled, id)
            assertEquals(NarrowReason, action.reason, id)
        }
        // Tab hides and shows the panels in any window, as it always has.
        assertTrue(narrow.first { it.id == "toggle-panels" }.enabled)
        val hidden = actions(gates(bottomShown = false))
        assertTrue(hidden.first { it.id == "toggle-bottom" }.enabled, "the toggle shows it again")
        assertFalse(hidden.first { it.id == "bottom-tab-analysis" }.enabled)
        assertTrue(actions().first { it.id == "bottom-tab-analysis" }.enabled)
    }

    // ---- the filter ----

    @Test
    fun anEmptyQueryListsEverythingInOrder() {
        val all = actions().map { it.label }
        assertEquals(all, labels(""))
        assertEquals(all, labels("   "))
        assertEquals(all, labels("⌘"), "a query with no letters or digits asks for nothing")
    }

    @Test
    fun caseDoesNotMatter() {
        assertEquals(listOf("Redo"), labels("RED"))
        assertEquals(labels("save"), labels("SaVe"))
    }

    @Test
    fun everyWordOfTheQueryMustStartAWordOfTheLabel() {
        assertEquals(listOf("Save", "Save as…"), labels("sav"))
        assertEquals(listOf("Save as…"), labels("sav as"))
        // Words may come in any order, and punctuation in a label splits words.
        assertEquals(listOf("Save as…"), labels("as save"))
        assertEquals(listOf("Play/Pause"), labels("pause"))
        // "play" starts a word of "Play/Pause" and one of "Back to player".
        assertEquals(listOf("Play/Pause", "Back to player"), labels("play"))
        assertEquals(
            listOf("Show/hide panels", "Show/hide layers panel", "Show/hide tracks panel", "Show/hide inspector panel"),
            labels("hide pan"),
        )
        // "tracks" starts a word of a toggle and of a tab, each in its place in the list.
        assertEquals(listOf("Show/hide tracks panel", "Show Tracks tab"), labels("tracks").let { found -> actions().map { it.label }.filter { it in found } })
    }

    @Test
    fun aQueryThatStartsNoWordMayStillBeScatteredThroughTheLabel() {
        assertTrue("Save as…" in labels("svs"))
        assertTrue("Duplicate" in labels("dpl"))
        assertEquals(emptyList(), labels("zzz"))
        // Out of order is not a subsequence.
        assertFalse(matchesQuery("Undo", "odn"))
    }

    @Test
    fun theResultsKeepTheFixedOrder() {
        val all = actions().map { it.label }
        for (query in listOf("s", "a", "sh", "o", "pan", "e")) {
            val found = labels(query)
            assertEquals(all.filter { it in found }, found, query)
        }
    }

    @Test
    fun aDisabledActionIsStillListed() {
        val list = actions(gates(redo = Availability(false, "there is nothing to redo")))
        val found = filterActions(list, "red")
        assertEquals(listOf("redo"), found.map { it.id })
        assertFalse(found.single().enabled)
    }

    // ---- the highlight ----

    @Test
    fun theHighlightWrapsAtBothEnds() {
        assertEquals(1, nextHighlight(0, 3, 1))
        assertEquals(0, nextHighlight(2, 3, 1))
        assertEquals(2, nextHighlight(0, 3, -1))
        assertEquals(0, nextHighlight(0, 0, 1))
        assertEquals(0, nextHighlight(0, 1, -1))
    }

    @Test
    fun theHighlightStartsOnTheFirstRowThatCanRun() {
        val list = actions(gates(undo = Availability(false, "there is nothing to undo")))
        assertEquals(0, firstEnabled(list))
        val onlyUndo = filterActions(list, "undo")
        assertEquals(0, firstEnabled(onlyUndo), "none can run: the first row")
        val redoAndUndo = actions(gates(undo = Availability(false, "x"))).filter { it.id in setOf("undo", "redo") }
        assertEquals(1, firstEnabled(redoAndUndo))
        assertNotNull(redoAndUndo.getOrNull(1))
        assertEquals(0, firstEnabled(emptyList()))
    }
}
