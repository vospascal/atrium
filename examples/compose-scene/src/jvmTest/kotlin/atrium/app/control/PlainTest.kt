package atrium.app.control

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import atrium.app.LaunchOptions
import atrium.app.ui.node
import atrium.engine.UiException
import java.awt.event.KeyEvent
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The parts of the control channel that need no window: reading targets, JSON, keys and the launch options. */
class PlainTest {
    private fun node(id: String, name: String, role: String = "button", enabled: Boolean = true) =
        InspectedNode(id, role, name, enabled, NodeState(), NodeRect(0.0, 0.0, 10.0, 10.0), listOf("click"))

    private val nodes = listOf(
        node("rain", "Rain", "pin"),
        node("layers.row.rain", "Rain", "row"),
        node("button.undo", "Undo"),
        node("button.redo", "Redo", enabled = false),
        node("button.save", "Save"),
        node("button.save-as", "Save as…"),
    )

    @Test
    fun anIdIsFoundBeforeAName() {
        assertEquals("rain", resolveTarget(nodes, "rain", null).id)
        assertEquals("button.undo", resolveTarget(nodes, "Undo", null).id)
        assertEquals("layers.row.rain", resolveTarget(nodes, "Rain", "row").id)
    }

    @Test
    fun aNameTwoNodesHaveIsRefusedWithTheirIds() {
        val failure = assertFailsWith<UiException.Failed> { resolveTarget(nodes, "Rain", null) }
        assertTrue("`rain` (pin)" in failure.reason && "`layers.row.rain` (row)" in failure.reason, failure.reason)
    }

    @Test
    fun aMissingTargetSaysWhatIsClose() {
        val failure = assertFailsWith<UiException.Failed> { resolveTarget(nodes, "sav", null) }
        assertTrue("button.save" in failure.reason && "button.save-as" in failure.reason, failure.reason)
        assertTrue("disabled" in assertFailsWith<UiException.Failed> { resolveTarget(nodes, "Redo", null) }.reason)
    }

    @Test
    fun theInnermostNodeAtAPointIsTheOneWithTheSmallestRect() {
        val inner = node("inner", "Inner").copy(rect = NodeRect(2.0, 2.0, 2.0, 2.0))
        val outer = node("outer", "Outer").copy(rect = NodeRect(0.0, 0.0, 10.0, 10.0))
        assertEquals("inner", nodeAt(listOf(outer, inner), 3.0, 3.0)?.id)
        assertEquals("outer", nodeAt(listOf(outer, inner), 8.0, 8.0)?.id)
        assertNull(nodeAt(listOf(outer, inner), 50.0, 50.0))
    }

    @Test
    fun slugsAreLowerCaseWordsJoinedByDashes() {
        assertEquals("mute-rain-on-leaves", slug("Mute Rain on leaves"))
        assertEquals("save-as", slug("Save as…"))
        assertEquals("", slug("…"))
    }

    /**
     * Two controls that read the same get two ids, one without a number and one with: an id is the key a script
     * comes back with, so none may be shared. A tag a person chose is never taken by an id made up from a name.
     */
    @Test
    fun nodesWithTheSameNameGetIdsOfTheirOwn() = SceneSurface(300, 200, 1f) {
        Column {
            BasicText("Alpha", Modifier.clickable(role = Role.Button) {})
            BasicText("Alpha", Modifier.clickable(role = Role.Button) {})
            BasicText("Beta", Modifier.clickable(role = Role.Button) {}.node(id = "button.alpha.2"))
            Column(Modifier.size(20.dp).node(id = "map", name = "Map", kind = "map")) {}
        }
    }.use { surface ->
        surface.settle()
        val listed = surface.onUiThread { inspect(surface.semanticsOwners, 1f, 300f, 200f, null).nodes }
        val ids = listed.map { it.id }
        assertEquals(ids.size, ids.toSet().size, "ids: $ids")
        assertTrue("button.alpha" in ids && "button.alpha.3" in ids && "button.alpha.2" in ids, "ids: $ids")
        assertEquals("map", listed.single { it.role == "map" }.id)
    }

    @Test
    fun jsonRoundTrips() {
        val text = """{"a":[1,2.5,"x\n\"y\"",true,null],"b":{"c":-3e2}}"""
        val value = parseJson(text)
        assertEquals(mapOf("a" to listOf(1.0, 2.5, "x\n\"y\"", true, null), "b" to mapOf("c" to -300.0)), value)
        assertEquals("""{"a":[1,2.5,"x\n\"y\"",true,null],"b":{"c":-300}}""", writeJson(value))
        assertFailsWith<IllegalArgumentException> { parseJson("{\"a\":") }
        assertFailsWith<IllegalArgumentException> { parseJson("{} x") }
    }

    @Test
    fun keysAreNamedByNameOrCharacter() {
        val undo = keyActionOf("Z", modifiersOf(listOf("meta")))
        assertEquals(KeyEvent.VK_Z, undo.code)
        assertEquals(setOf(KeyModifier.Meta), undo.modifiers)
        assertEquals(KeyEvent.VK_ESCAPE, keyActionOf("Escape", emptySet()).code)
        assertEquals(KeyEvent.VK_LEFT, keyActionOf("arrowleft", emptySet()).code)
        assertEquals('A', keyActionOf("a", setOf(KeyModifier.Shift)).character)
        assertTrue("one character" in assertFailsWith<UiException.Failed> { keyActionOf("Hyper", emptySet()) }.reason)
    }

    @Test
    fun launchOptionsReadArgumentsThenEnvironment() {
        assertEquals(LaunchOptions("scenes", null, false), LaunchOptions.read(emptyArray(), emptyMap()))
        assertEquals(LaunchOptions("mine", 0, true), LaunchOptions.read(arrayOf("--control", "0", "mine"), mapOf("ATRIUM_SILENT" to "1")))
        assertEquals(LaunchOptions("scenes", 4000, false), LaunchOptions.read(emptyArray(), mapOf("ATRIUM_CONTROL_PORT" to "4000")))
        assertEquals(5000, LaunchOptions.read(arrayOf("--control=5000"), mapOf("ATRIUM_CONTROL_PORT" to "4000")).controlPort)
        assertFailsWith<IllegalArgumentException> { LaunchOptions.read(arrayOf("--control", "70000"), emptyMap()) }
        assertFailsWith<IllegalArgumentException> { LaunchOptions.read(arrayOf("--wat"), emptyMap()) }
    }
}
