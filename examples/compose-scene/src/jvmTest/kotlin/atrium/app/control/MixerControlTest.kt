package atrium.app.control

import atrium.app.editor.BottomTab
import atrium.engine.Command
import atrium.engine.HeadTrackingStatus
import atrium.engine.Output
import atrium.engine.Position
import atrium.engine.RenderMode
import atrium.engine.ChannelMode
import atrium.engine.SourceTelemetry
import atrium.engine.Telemetry
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/**
 * The Mixer tab in a scene drawn without a window: what a strip says to anything reading the window (a group named after the sound, a fader,
 * a meter and two buttons called after it), and what a real press, drag or key on each sends the engine.
 */
class MixerControlTest {
    /** The mixer open, with telemetry in which the frog reaches the listener at 52 dB and the robin at 74. */
    private fun withMixer(block: (AppFixture) -> Unit) = AppFixture().use { fixture ->
        fixture.app.workspace.bottomTab = BottomTab.Mixer
        fixture.app.session.telemetry = Telemetry(
            sources = listOf(heard(fixture, "frog", 0, 52f, 58f), heard(fixture, "robin", 1, 74f, 80f), heard(fixture, "rain", 2, 0f, 0f)),
            peaksDb = listOf(-20f, -20f),
            output = Output(RenderMode.HRTF, ChannelMode.STEREO),
            channelsInUse = emptyList(),
            volume = 0f,
            listenerFacing = Position(0f, 1f, 0f),
            headTracking = HeadTrackingStatus.OFF,
        )
        block(fixture)
    }

    private fun heard(fixture: AppFixture, id: String, slot: Int, level: Float, held: Float): SourceTelemetry {
        val sound = fixture.engine.scene().sources.first { it.id == id }
        return SourceTelemetry(id, slot.toUShort(), sound.position, -10f, false, Position(1f, 0f, 0f), null, 0u, level, held)
    }

    /** One strip a sound, a group named after it, in the order of the Layers panel (folders in turn, Creatures and its Birds, then Weather). */
    @Test
    fun eachSoundHasAStripNamedAfterItInTheLayersOrder() = withMixer { fixture ->
        val strips = fixture.inspect("panel.bottom").filter { it.role == "strip" }
        assertEquals(listOf("mixer.strip.frog", "mixer.strip.robin", "mixer.strip.rain"), strips.map { it.id })
        assertEquals(listOf("Frog", "Robin", "Rain"), strips.map { it.name })
        assertTrue(strips.zipWithNext().all { (left, right) -> left.rect.x < right.rect.x }, "side by side")
        assertTrue(strips.all { "click" in it.actions })
    }

    @Test
    fun everyStripHasAFaderAMeterAndTwoButtonsCalledAfterItsSound() = withMixer { fixture ->
        val nodes = fixture.inspect("panel.bottom")
        val fader = nodes.single { it.id == "mixer.fader.frog" }
        assertEquals("Level Frog", fader.name)
        assertEquals("slider", fader.role)
        assertEquals(65.0, fader.state.value, "the value is the level in dB SPL at 1 m")
        assertEquals("65.0 dB SPL at 1 m", fader.state.detail)
        val meter = nodes.single { it.id == "mixer.meter.frog" }
        assertEquals("Meter Frog", meter.name)
        assertEquals("Frog reaches you at 52 dB SPL", meter.state.detail)
        assertEquals("Robin reaches you at 74 dB SPL, loud", nodes.single { it.id == "mixer.meter.robin" }.state.detail)
        assertEquals("Rain is not heard now", nodes.single { it.id == "mixer.meter.rain" }.state.detail)
        for (id in listOf("frog", "robin", "rain")) {
            assertEquals("button", nodes.single { it.id == "mixer.mute.$id" }.role)
            assertEquals("Mute ${id.replaceFirstChar { it.uppercase() }}", nodes.single { it.id == "mixer.mute.$id" }.name)
            assertEquals("Solo ${id.replaceFirstChar { it.uppercase() }}", nodes.single { it.id == "mixer.solo.$id" }.name)
        }
    }

    /** The control names rule of the whole editor holds with the mixer open: nothing nameless, no role with two nodes of a name. */
    @Test
    fun withTheMixerOpenNoControlIsNamelessOrSharesAName() = withMixer { fixture ->
        val nodes = fixture.inspect()
        val controls = nodes.filter { it.role in setOf("button", "switch", "tab", "row", "slider", "radio", "field", "pin", "strip", "meter") }
        val nameless = controls.filter { it.name.isEmpty() }.map { it.id }
        assertTrue(nameless.isEmpty(), "controls without a name: $nameless")
        val shared = controls.groupBy { it.role to it.name }.filterValues { it.size > 1 }.mapValues { (_, group) -> group.map { it.id } }
        assertTrue(shared.isEmpty(), "names shared inside a role: $shared")
        assertEquals(nodes.size, nodes.map { it.id }.toSet().size, "every node has an id of its own")
        assertEquals(1, nodes.count { it.role == "tab" && it.name == "Mixer" })
    }

    /** One drag of the fader is one gesture, up is louder, and a second drag is another step. */
    @Test
    fun draggingAFaderUpRaisesTheSoundsLevelInOneStep() = withMixer { fixture ->
        val fader = fixture.inspect("panel.bottom").single { it.id == "mixer.fader.frog" }
        val x = fader.rect.centreX
        fixture.ask("ui.drag", """{"from":{"x":$x,"y":${fader.rect.centreY}},"to":{"x":$x,"y":${fader.rect.centreY - 30}}}""")
        val levels = fixture.engine.calls.filter { it.first is Command.SoundLevel }
        assertTrue(levels.size > 1, "a drag is many levels: ${fixture.engine.calls}")
        assertEquals(1, levels.map { it.second }.toSet().size, "one gesture")
        assertTrue(levels.all { it.second != null })
        val last = (levels.last().first as Command.SoundLevel).levelDb
        assertTrue(last > 65f, "dragged up from 65 to $last")
        assertEquals("frog", (levels.last().first as Command.SoundLevel).sound)
        fixture.ask("ui.drag", """{"from":{"x":$x,"y":${fader.rect.centreY}},"to":{"x":$x,"y":${fader.rect.centreY + 20}}}""")
        val gestures = fixture.engine.calls.filter { it.first is Command.SoundLevel }.map { it.second }.toSet()
        assertEquals(2, gestures.size, "the second drag is another step")
    }

    /** A press on the fader that does not move sets nothing: a click is not a level. */
    @Test
    fun aClickOnAFaderChangesNothingButTakesTheKeyboard() = withMixer { fixture ->
        fixture.ask("ui.click", """{"target":"mixer.fader.frog"}""")
        assertTrue(fixture.engine.calls.none { it.first is Command.SoundLevel }, "calls: ${fixture.engine.calls}")
        fixture.ask("ui.key", """{"key":"ArrowUp"}""")
        assertEquals(listOf<Command>(Command.SoundLevel("frog", 65.5f)), fixture.engine.calls.map { it.first }, "half a decibel louder")
        fixture.ask("ui.key", """{"key":"ArrowDown","modifiers":["shift"]}""")
        // The recording engine keeps the scene's level at 65, so ten steps down is 5 dB under that.
        assertEquals(Command.SoundLevel("frog", 60f), fixture.engine.calls.last().first, "Shift moves ten steps")
    }

    @Test
    fun muteAndSoloAreTheEnginesCommandsAndShowOnTheStrip() = withMixer { fixture ->
        fixture.ask("ui.click", """{"target":"mixer.mute.frog"}""")
        assertTrue(fixture.engine.calls.any { it.first == Command.SoundMute("frog", true) })
        val after = fixture.inspect("panel.bottom")
        assertEquals(true, after.single { it.id == "mixer.mute.frog" }.state.selected, "the button is down")
        assertEquals(true, after.single { it.id == "mixer.strip.frog" }.state.muted)
        assertEquals(true, fixture.inspect("panel.layers").single { it.id == "layers.row.frog" }.state.muted, "the Layers panel shows it too")
        fixture.ask("ui.click", """{"target":"mixer.solo.robin"}""")
        val muted = fixture.engine.calls.map { it.first }.filterIsInstance<Command.SoundMute>().filter { it.muted }.map { it.sound }.toSet()
        assertEquals(setOf("frog", "rain"), muted, "robin alone: the others are muted through the engine")
        assertEquals(true, fixture.inspect("panel.bottom").single { it.id == "mixer.solo.robin" }.state.selected)
        fixture.ask("ui.click", """{"target":"mixer.solo.robin"}""")
        assertEquals(false, fixture.inspect("panel.bottom").single { it.id == "mixer.solo.robin" }.state.selected)
        assertEquals(true, fixture.inspect("panel.bottom").single { it.id == "mixer.strip.frog" }.state.muted, "the sound muted by hand before the solo is muted still")
    }

    /** A click on a strip selects the sound, as on the map and in the Layers panel: the same selection. */
    @Test
    fun clickingAStripSelectsItsSound() = withMixer { fixture ->
        val strip = fixture.inspect("panel.bottom").single { it.id == "mixer.strip.robin" }
        // Beside the strip's controls, on its name.
        fixture.ask("ui.click", """{"x":${strip.rect.x + strip.rect.width / 2},"y":${strip.rect.y + 14}}""")
        assertEquals(true, fixture.inspect().single { it.id == "mixer.strip.robin" }.state.selected)
        assertEquals(true, fixture.inspect("panel.layers").single { it.id == "layers.row.robin" }.state.selected)
        assertNotEquals(true, fixture.inspect().single { it.id == "mixer.strip.frog" }.state.selected)
    }

    /** A control the engine says cannot work is disabled, and its reason is what a reader gets. */
    @Test
    fun aMuteTheEngineRefusesIsDisabledWithItsReason() = withMixer { fixture ->
        fixture.engine.unavailable = { if (it is Command.SoundMute) "the scene is closing" else null }
        fixture.app.session.description = fixture.engine.scene().copy(temperatureC = 21f)
        val nodes = fixture.inspect("panel.bottom")
        val mute = nodes.single { it.id == "mixer.mute.frog" }
        assertEquals(false, mute.enabled)
        assertEquals("the scene is closing", mute.state.detail)
        assertEquals(false, nodes.single { it.id == "mixer.solo.frog" }.enabled)
    }
}
