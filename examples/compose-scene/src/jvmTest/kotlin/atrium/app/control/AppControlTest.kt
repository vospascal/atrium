package atrium.app.control

import atrium.engine.Command
import atrium.engine.UiException
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * What the control channel's `ui.*` methods answer for the editor, in a scene drawn without a window: the
 * tree they read is the window's semantics, and a click or a key is a real event into the scene, so
 * what it changes is what a person's would change.
 */
class AppControlTest {
    /** The map publishes each sound as a pin whose id is the sound's id and whose name is its name, and the listener too. */
    @Test
    fun theMapPublishesEachSoundAsAPinByItsId() = withFixture { fixture ->
        val pins = fixture.inspect().filter { it.role == "pin" }
        assertEquals(setOf("frog", "robin", "rain", "Listener"), pins.map { it.id }.toSet())
        assertEquals("Frog", pins.first { it.id == "frog" }.name)
        assertTrue(pins.all { "click" in it.actions && "drag" in it.actions || it.id == "Listener" }, "a pin can be clicked and dragged")
    }

    /** A layer's row and its mute are nodes of their own, named after the layer and its sound. */
    @Test
    fun layerRowsAndTheirEarsAreNodes() = withFixture { fixture ->
        val nodes = fixture.inspect("panel.layers")
        val row = nodes.single { it.id == "layers.row.rain" }
        assertEquals("row", row.role)
        assertEquals("Rain", row.name)
        assertEquals(false, row.state.muted)
        val ear = nodes.single { it.id == "layers.ear.rain" }
        assertEquals("Mute Rain", ear.name)
        assertEquals("switch", ear.role)
        assertTrue(nodes.none { it.id == "frog" }, "the pins are not in the layers panel")
    }

    /**
     * What a person or an agent presses by name must be told apart by name: among the controls (not text) of the editor
     * no role has two nodes of one name, and none is nameless. A sound's pin and its layers row both being
     * called after the sound is the one place a name is shared, between two roles, which a click may name.
     */
    @Test
    fun controlsHaveNamesAndNoRoleSharesOne() = withFixture { fixture ->
        val controls = fixture.inspect().filter { it.role in setOf("button", "switch", "tab", "row", "slider", "radio", "field", "pin") }
        val nameless = controls.filter { it.name.isEmpty() }.map { it.id }
        assertTrue(nameless.isEmpty(), "controls without a name: $nameless")
        val shared = controls.groupBy { it.role to it.name }.filterValues { it.size > 1 }.mapValues { (_, nodes) -> nodes.map { it.id } }
        assertTrue(shared.isEmpty(), "names shared inside a role: $shared")
        val ids = fixture.inspect().map { it.id }
        assertEquals(ids.size, ids.toSet().size, "every node has an id of its own")
    }

    /** `panel` limits the tree to one part of the window and says which are there when it names none. */
    @Test
    fun aPanelLimitsTheTree() = withFixture { fixture ->
        val inspector = fixture.inspect("panel.inspector")
        assertTrue(inspector.isNotEmpty() && inspector.none { it.id == "map" || it.id.startsWith("layers.") })
        val refused = assertFailsWith<UiException.Failed> { fixture.ask("ui.inspect", """{"panel":"panel.nowhere"}""") }
        assertTrue("panel.layers" in refused.reason && "map" in refused.reason, refused.reason)
    }

    @Test
    fun inspectSaysWhereTheWindowIsAndWhatItShows() = withFixture { fixture ->
        val reply = fixture.ask("ui.inspect")
        assertEquals("editor", reply["screen"])
        assertEquals("light", reply["theme"])
        @Suppress("UNCHECKED_CAST")
        val window = reply["window"] as Map<String, Any?>
        assertEquals(mapOf("width" to 1240.0, "height" to 900.0, "scale" to 1.0), window)
    }

    /** A click on an ear is a pointer event at its centre: it reaches the ear and the engine is told to mute the sound. */
    @Test
    fun clickingAnEarMutesTheSound() = withFixture { fixture ->
        val reply = fixture.ask("ui.click", """{"target":"Mute Frog"}""")
        assertEquals("layers.ear.frog", reply["clicked"])
        assertTrue(fixture.engine.calls.any { it.first == Command.SoundMute("frog", true) }, "calls: ${fixture.engine.calls}")
        val ear = fixture.inspect("panel.layers").single { it.id == "layers.ear.frog" }
        assertEquals(true, ear.state.muted)
    }

    /** A mute made through the engine, as the control channel's `engine.execute` makes one, shows on the ear after the app syncs; the app keeps no mute of its own. */
    @Test
    fun aMuteMadeThroughTheEngineShowsOnTheEar() = withFixture { fixture ->
        fixture.engine.execute(Command.SoundMute("rain", true))
        assertEquals(false, fixture.inspect("panel.layers").single { it.id == "layers.row.rain" }.state.muted, "the panel has not looked yet")
        fixture.app.session.syncWithEngine()
        val nodes = fixture.inspect("panel.layers")
        assertEquals(true, nodes.single { it.id == "layers.row.rain" }.state.muted)
        assertEquals(false, nodes.single { it.id == "layers.row.frog" }.state.muted)
        // The app's own click still goes the same way, and undoes it.
        fixture.ask("ui.click", """{"target":"Mute Rain"}""")
        assertTrue(fixture.engine.calls.contains(Command.SoundMute("rain", false) to null), "calls: ${fixture.engine.calls}")
        assertEquals(false, fixture.inspect("panel.layers").single { it.id == "layers.row.rain" }.state.muted)
    }

    /** Undo is disabled with nothing to undo and the node carries the engine's reason; after an edit it is enabled and names the step. */
    @Test
    fun undoIsDisabledWithTheEnginesReasonAndNamesTheStepOnceThereIsOne() = withFixture { fixture ->
        val undo = fixture.inspect("panel.topbar").single { it.id == "button.undo" }
        assertEquals(false, undo.enabled)
        assertEquals("there is nothing to undo", undo.state.detail)
        fixture.app.session.level("frog", 40f)
        val after = fixture.inspect("panel.topbar").single { it.id == "button.undo" }
        assertEquals(true, after.enabled)
        assertEquals("Undo step 1", after.state.detail)
    }

    /** Duplicate is disabled with the engine's reason when no voice is free, and the node carries it. */
    @Test
    fun duplicateIsDisabledWhenTheEngineSaysNoVoiceIsFree() = withFixture { fixture ->
        fixture.ask("ui.click", """{"target":"robin","role":"pin"}""")
        val before = fixture.inspect("panel.layers").single { it.id == "layers.action.duplicate" }
        assertEquals(true, before.enabled)
        fixture.engine.unavailable = { if (it is Command.SoundDuplicate) "all 16 voices are in use" else null }
        fixture.app.session.description = fixture.engine.scene().copy(temperatureC = 21f)
        val after = fixture.inspect("panel.layers").single { it.id == "layers.action.duplicate" }
        assertEquals(false, after.enabled)
        assertEquals("all 16 voices are in use", after.state.detail)
    }

    /** A click on a pin goes through the map's own hit test, and selects the sound: its row is selected after. */
    @Test
    fun clickingAPinSelectsTheSound() = withFixture { fixture ->
        fixture.ask("ui.click", """{"target":"robin"}""")
        val selected = fixture.inspect().filter { it.state.selected == true && it.role == "row" }.map { it.id }
        // Its folder shows as selected too, as it holds only selected sounds.
        assertEquals(listOf("layers.folder.Creatures/Birds", "layers.row.robin"), selected)
        assertTrue(fixture.inspect("panel.inspector").any { it.id == "slider.level" })
    }

    @Test
    fun aNameTwoNodesHaveNeedsARoleOrAnId() = withFixture { fixture ->
        val ambiguous = assertFailsWith<UiException.Failed> { fixture.ask("ui.click", """{"target":"Robin"}""") }
        assertTrue("`robin` (pin)" in ambiguous.reason && "`layers.row.robin` (row)" in ambiguous.reason, ambiguous.reason)
        assertEquals("robin", fixture.ask("ui.click", """{"target":"Robin","role":"pin"}""")["clicked"])
        val missing = assertFailsWith<UiException.Failed> { fixture.ask("ui.click", """{"target":"Rob"}""") }
        assertTrue("robin" in missing.reason, "it names what is close: ${missing.reason}")
        val disabled = assertFailsWith<UiException.Failed> { fixture.ask("ui.click", """{"target":"Redo"}""") }
        assertTrue("disabled" in disabled.reason, disabled.reason)
    }

    /** ⌘Z reaches the editor's key handler and undoes: the session asks the engine to undo the scene. */
    @Test
    fun aKeyIsHandledByTheFocusedEditor() = withFixture { fixture ->
        // With nothing to undo the key does nothing (the engine says so); after an edit it undoes it.
        fixture.app.session.level("frog", 40f)
        val reply = fixture.ask("ui.key", """{"key":"Z","modifiers":["meta"]}""")
        assertEquals(true, reply["handled"])
        assertEquals(listOf("meta"), reply["modifiers"])
        val deadline = System.currentTimeMillis() + 5_000
        while (fixture.engine.calls.none { it.first is Command.EditUndo } && System.currentTimeMillis() < deadline) Thread.sleep(20)
        assertTrue(fixture.engine.calls.any { it.first is Command.EditUndo }, "calls: ${fixture.engine.calls}")
        assertFailsWith<UiException.Failed> { fixture.ask("ui.key", """{"key":"Z","modifiers":["hyper"]}""") }
    }

    /** A drag from a pin to a point is one gesture of moves, and the sound is placed where it ended. */
    @Test
    fun draggingAPinMovesTheSound() = withFixture { fixture ->
        fixture.ask("ui.drag", """{"from":"frog","to":{"x":300,"y":200}}""")
        val moves = fixture.engine.calls.filter { it.first is Command.SoundPosition }
        assertTrue(moves.isNotEmpty(), "calls: ${fixture.engine.calls}")
        assertEquals(1, moves.map { it.second }.toSet().size, "one gesture, one undo step")
    }

    /** The screenshot of the window is a PNG as large as the window at its scale; one at another size and theme is drawn on its own. */
    @Test
    fun screenshotsAreWrittenAtTheSizeAndThemeAsked() = withFixture { fixture ->
        val folder = File("examples/compose-scene/build/screenshots").apply { mkdirs() }
        val own = File(folder, "control-window.png")
        val reply = fixture.ask("ui.screenshot", """{"path":"${own.absolutePath}"}""")
        assertEquals(mapOf("path" to own.absolutePath, "width" to 1240.0, "height" to 900.0, "scale" to 1.0, "theme" to "light"), reply)
        assertPng(own, 1240, 900)

        val dark = File(folder, "control-dark-small.png")
        val other = fixture.ask("ui.screenshot", """{"path":"${dark.absolutePath}","width":800,"height":480,"theme":"dark","scale":2}""")
        assertEquals(mapOf("path" to dark.absolutePath, "width" to 800.0, "height" to 480.0, "scale" to 2.0, "theme" to "dark"), other)
        assertPng(dark, 1600, 960)
        // The dark picture is dark where the light one has its paper.
        assertTrue(brightness(dark) < brightness(own) - 60, "dark ${brightness(dark)} against light ${brightness(own)}")
        assertEquals("light", fixture.ask("ui.inspect")["theme"], "the window's own theme is not changed")
    }

    /**
     * The editor at the narrowest width that still shows its three panels is drawn: the timeline's hour labels once
     * asked for a position in a range that was empty there (found by an agent's screenshot at 900 × 560).
     */
    @Test
    fun theEditorIsDrawnAtTheNarrowestWideLayout() = withFixture { fixture ->
        val file = File("examples/compose-scene/build/screenshots/control-900x560.png")
        fixture.ask("ui.screenshot", """{"path":"${file.absolutePath}","width":900,"height":560}""")
        assertPng(file, 900, 560)
    }

    /** Without a path the picture goes under the write root the server passed, as `screenshots/screenshot-<unix>-<n>.png`. */
    @Test
    fun withoutAPathThePictureGoesUnderTheWriteRoot() = withFixture { fixture ->
        val root = File("examples/compose-scene/build/screenshots/root").apply { mkdirs() }
        val reply = fixture.ask("ui.screenshot", """{"write_root":"${root.absolutePath}"}""")
        val path = File(reply["path"] as String)
        assertNotNull(path.takeIf { it.isFile })
        assertTrue(path.parentFile == File(root.absoluteFile, "screenshots") && Regex("screenshot-\\d+-1\\.png").matches(path.name), path.path)
    }

    @Test
    fun otherMethodsAreRefusedWithTheListOfWhatIsAnswered() = withFixture { fixture ->
        val refused = assertFailsWith<UiException.Failed> { fixture.ask("ui.dance") }
        assertTrue("ui.inspect" in refused.reason, refused.reason)
        assertFailsWith<UiException.Failed> { fixture.control.handle("ui.inspect", "[1]") }
    }

    private fun withFixture(block: (AppFixture) -> Unit) = AppFixture().use(block)

    private fun assertPng(file: File, width: Int, height: Int) {
        val image = javax.imageio.ImageIO.read(file)
        assertEquals(width to height, image.width to image.height)
    }

    /** The mean grey of a picture's pixels. */
    private fun brightness(file: File): Double {
        val image = javax.imageio.ImageIO.read(file)
        var sum = 0.0
        for (y in 0 until image.height step 4) for (x in 0 until image.width step 4) {
            val rgb = image.getRGB(x, y)
            sum += ((rgb shr 16 and 255) + (rgb shr 8 and 255) + (rgb and 255)) / 3.0
        }
        return sum / ((image.height / 4) * (image.width / 4))
    }
}
