package atrium.app.control

import atrium.engine.Command
import atrium.app.ui.AtriumSize
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The command palette in the editor drawn without a window, driven through the control channel's keys and typing:
 * what a person does with ⌘K, the field, the arrows, Enter and Escape.
 */
class CommandPaletteTest {
    private fun AppFixture.palette() = inspect().filter { it.id == "panel.palette" || it.id.startsWith("palette.") }

    private fun AppFixture.rows() = palette().filter { it.id.startsWith("palette.action.") }

    private fun AppFixture.key(key: String, vararg modifiers: String) =
        ask("ui.key", """{"key":"$key","modifiers":[${modifiers.joinToString(",") { "\"$it\"" }}]}""")

    private fun AppFixture.type(text: String) = ask("ui.type", """{"text":"$text"}""")

    private fun AppFixture.waitFor(what: String, condition: () -> Boolean) {
        val deadline = System.currentTimeMillis() + 5_000
        while (!condition() && System.currentTimeMillis() < deadline) Thread.sleep(20)
        assertTrue(condition(), "$what; calls: ${engine.calls}")
    }

    /** ⌘K opens it with every action in order, and the field has the keys; a second ⌘K closes it. */
    @Test
    fun commandKOpensItAndClosesIt() = AppFixture().use { fixture ->
        assertTrue(fixture.palette().isEmpty())
        assertEquals(true, fixture.key("k", "meta")["handled"])
        val nodes = fixture.palette()
        assertEquals("Command palette", nodes.single { it.id == "panel.palette" }.name)
        // The list scrolls: the rows drawn are the first ones, in order.
        val shown = fixture.rows().map { it.id.removePrefix("palette.action.") }
        val all = listOf(
            "save", "save-as", "open", "undo", "redo", "duplicate", "play-pause", "toggle-panels", "toggle-left", "toggle-bottom", "toggle-right",
            "bottom-tab-tracks", "bottom-tab-analysis", "bottom-tab-lab", "bottom-tab-mixer", "hear-whole", "back",
        )
        assertTrue(shown.size >= 8 && shown == all.take(shown.size), "rows: $shown")
        assertTrue(nodes.single { it.id == "palette.field" }.let { it.role == "field" && it.name == "Command" })
        assertEquals("palette.field", fixture.ask("ui.inspect")["focus"])
        assertEquals(true, fixture.key("k", "meta")["handled"])
        assertEquals("screen.editor", fixture.ask("ui.inspect")["focus"], "the keys are the editor's again")
        assertTrue(fixture.palette().isEmpty())
    }

    /** The rows are named by their shortcut so none shares a name with the top bar's buttons, and each is big enough to press. */
    @Test
    fun rowsAreNamedUniquelyAndBigEnough() = AppFixture().use { fixture ->
        fixture.key("k", "meta")
        val rows = fixture.rows()
        assertTrue(rows.all { it.role == "button" && it.name.isNotEmpty() })
        val everyControl = fixture.inspect().filter { it.role in setOf("button", "switch", "tab", "row", "slider", "radio", "field", "pin") }
        val shared = everyControl.groupBy { it.role to it.name }.filterValues { it.size > 1 }.mapValues { (_, nodes) -> nodes.map { it.id } }
        assertTrue(shared.isEmpty(), "names shared inside a role: $shared")
        assertEquals("Save (⌘S)", rows.single { it.id == "palette.action.save" }.name)
        assertEquals("Redo (⇧⌘Z)", rows.single { it.id == "palette.action.redo" }.name)
        val minimum = AtriumSize.MinimumTarget.value.toDouble()
        val small = rows.filter { it.rect.height < minimum || it.rect.width < minimum }.map { it.id }
        assertTrue(small.isEmpty(), "rows under $minimum dp: $small")
    }

    /** Undo and Redo carry the engine's reason while there is nothing to go to, and Duplicate says a sound must be selected. */
    @Test
    fun anActionThatCannotRunIsDisabledWithItsReason() = AppFixture().use { fixture ->
        fixture.key("k", "meta")
        val rows = fixture.rows().associateBy { it.id.removePrefix("palette.action.") }
        assertEquals(false, rows.getValue("undo").enabled)
        assertEquals("there is nothing to undo", rows.getValue("undo").state.detail)
        assertEquals(false, rows.getValue("redo").enabled)
        assertEquals(false, rows.getValue("duplicate").enabled)
        assertEquals("Select a sound first", rows.getValue("duplicate").state.detail)
        assertEquals(true, rows.getValue("save").enabled)
        // A click on a disabled row is refused, as on a disabled button.
        assertTrue(runCatching { fixture.ask("ui.click", """{"target":"palette.action.undo"}""") }.isFailure)
    }

    /** Typing "red" leaves Redo, and Enter runs it and closes the palette. */
    @Test
    fun typingRedLeavesRedoAndEnterRunsIt() = AppFixture().use { fixture ->
        fixture.app.session.level("frog", 40f)
        fixture.key("z", "meta")
        fixture.waitFor("the undo reaches the engine") { fixture.engine.calls.any { it.first is Command.EditUndo } }
        fixture.app.session.syncWithEngine()
        fixture.key("k", "meta")
        fixture.type("red")
        assertEquals(listOf("palette.action.redo"), fixture.rows().map { it.id })
        assertTrue(fixture.rows().single().enabled, "after an undo there is a step to redo")
        fixture.key("Enter")
        fixture.waitFor("the redo reaches the engine") { fixture.engine.calls.any { it.first is Command.EditRedo } }
        assertTrue(fixture.palette().isEmpty(), "it closes after running")
    }

    /** Space and Tab typed into the field are letters for it: the editor's bare-key shortcuts are off while it is open. */
    @Test
    fun theEditorsBareKeysAreOffWhileTheFieldHasTheKeys() = AppFixture().use { fixture ->
        fixture.key("k", "meta")
        fixture.type("save as")
        assertEquals(listOf("palette.action.save-as"), fixture.rows().map { it.id })
        fixture.key("Tab")
        fixture.key("Space")
        assertTrue(fixture.app.workspace.leftShown && fixture.app.workspace.rightShown && fixture.app.workspace.bottomShown, "Tab did not hide the panels")
        assertTrue(fixture.engine.calls.none { it.first is Command.TransportPause }, "Space did not pause: ${fixture.engine.calls}")
        assertFalse(fixture.app.session.paused)
        // The editor's own commands wait too: ⌘S saves nothing while the palette is open.
        fixture.key("s", "meta")
        assertTrue(fixture.engine.calls.none { it.first is Command.SceneSave }, "calls: ${fixture.engine.calls}")
    }

    /** The arrows move the highlight, which wraps; Enter runs the one highlighted. */
    @Test
    fun theArrowsMoveTheHighlightAndEnterRunsIt() = AppFixture().use { fixture ->
        fixture.key("k", "meta")
        // The list scrolls to the highlighted row, which takes a few frames to arrive.
        fun highlighted(): String {
            repeat(20) {
                fixture.rows().singleOrNull { it.state.selected == true }?.let { return it.id.removePrefix("palette.action.") }
            }
            error("the highlighted row is not drawn: ${fixture.rows().map { it.id }}")
        }
        assertEquals("save", highlighted())
        fixture.key("ArrowDown")
        assertEquals("save-as", highlighted())
        fixture.key("ArrowUp")
        fixture.key("ArrowUp")
        assertEquals("back", highlighted(), "up from the first row wraps to the last")
        fixture.key("ArrowDown")
        assertEquals("save", highlighted())
        // Typing starts the highlight again on the first row that can run: of "Undo" and "Redo" (both disabled) the
        // first row, and of "Duplicate" and "Undo" ("do" starts neither, "d" and "o" are in both) none can, so also the first.
        fixture.type("redo")
        assertEquals("redo", highlighted())
    }

    /** A click on a row runs it. */
    @Test
    fun aClickOnARowRunsIt() = AppFixture().use { fixture ->
        fixture.key("k", "meta")
        fixture.ask("ui.click", """{"target":"palette.action.play-pause"}""")
        fixture.waitFor("the transport is paused") { fixture.engine.calls.any { it.first is Command.TransportPause } }
        assertTrue(fixture.palette().isEmpty())
        assertTrue(fixture.app.session.paused)
    }

    /** Escape closes it and the keys go back to the editor: ⌘K opens it again and Tab hides the panels. */
    @Test
    fun escapeClosesItAndTheKeysReturnToTheEditor() = AppFixture().use { fixture ->
        fixture.key("k", "meta")
        fixture.type("x")
        fixture.key("Escape")
        assertTrue(fixture.palette().isEmpty())
        fixture.key("Tab")
        assertFalse(fixture.app.workspace.leftShown, "Tab is the editor's again")
        fixture.key("Tab")
        assertTrue(fixture.app.workspace.leftShown)
    }

    /** A query nothing answers says so, and Enter does nothing. */
    @Test
    fun aQueryNothingAnswersShowsNoRows() = AppFixture().use { fixture ->
        fixture.key("k", "meta")
        fixture.type("zzz")
        assertTrue(fixture.rows().isEmpty())
        fixture.key("Enter")
        assertTrue(fixture.palette().isNotEmpty(), "still open")
    }

    /**
     * The editor's key handler turns a key into an action only through the list, so a shortcut and its row cannot
     * disagree. Reads the source: the one key it names is S, held to hear a selection alone, which is not an action.
     */
    @Test
    fun theKeyHandlerNamesNoKeyButSToHearAlone() {
        val source = File("examples/compose-scene/src/commonMain/kotlin/atrium/app/editor/Editor.kt").readLines()
            .map { it.substringBefore("//") }
            .filterNot { it.trimStart().startsWith("*") || it.trimStart().startsWith("/*") }
        val named = source.flatMap { line -> Regex("""\bKey\.(\w+)""").findAll(line).map { it.groupValues[1] }.toList() }.toSet()
        assertEquals(setOf("S"), named, "keys named in Editor.kt")
    }
}
