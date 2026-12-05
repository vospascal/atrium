package atrium.app.control

import atrium.app.player.bearingText
import atrium.engine.ChannelMode
import atrium.engine.Command
import atrium.engine.EngineException
import atrium.engine.OutputMode
import atrium.engine.Renderer
import atrium.engine.SpeakerChannel
import atrium.engine.headTrackers
import atrium.engine.rendererRefusal
import atrium.engine.setupBearings
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/**
 * The editor of one listening setup, driven as a hand would: cards and chips to choose a sound, fields to type in,
 * a floor plan with speakers to drag and press. The engine records, so no sound is played anywhere.
 */
class SetupEditorTest {
    /** Room setup, tall enough that the whole editor is drawn: what is below the fold is not in the tree. */
    private fun inEditor(setup: String = "Desk", inUse: Boolean = false, block: (AppFixture) -> Unit) = AppFixture(heightDp = 2600).use { fixture ->
        if (inUse) fixture.playOnDesk()
        fixture.openPage("room-setup")
        fixture.press("setups.edit.$setup")
        block(fixture)
    }

    /** The setup in use is Desk: the scene plays on it, as saved. */
    private fun AppFixture.playOnDesk() {
        val output = app.session.output
        output.choose(output.setups[1])
        until("desk playing") { output.playing?.name == "Desk" && !output.switching }
        engine.calls.clear()
    }

    private fun AppFixture.bearingOf(channel: String): String {
        press("setup.editor.speaker.$channel")
        return detail("setup.editor.bearing") ?: ""
    }

    private fun AppFixture.saved(name: String) = app.session.output.setups.first { it.name == name }

    @Test
    fun theEditorHasItsSectionsInOrder() = inEditor { fixture ->
        val order = listOf(
            "setup.editor.back", "setup.editor.name", "setup.editor.mode.stereo", "setup.editor.renderer.automatic",
            "setup.editor.calibration", "setup.editor.room.width", "setup.editor.room.seat-left", "setup.editor.bearing",
            "setup.editor.speaker.left", "setup.editor.save",
        ).map { fixture.node(it) }
        assertEquals(order.map { it.rect.y }.sorted(), order.map { it.rect.y }, "${order.map { it.id }}")
        assertEquals("← Back to setups", fixture.node("setup.editor.back").name)
        assertEquals(listOf("SOUND", "ROOM", "SPEAKER POSITIONS"), fixture.inspect().map { it.name }.filter { it in setOf("SOUND", "ROOM", "SPEAKER POSITIONS") })
        assertTrue(fixture.inspect().any { it.name == "The walls and listening seat are shared by every layout in this room." })
        assertEquals(listOf("Default setup", "Discard changes", "Save setup"), listOf("default", "discard", "save").map { fixture.node("setup.editor.${it}").name })
        assertTrue(fixture.inspect().none { it.role == "tab" && it.name.contains("layout", ignoreCase = true) }, "no layout tabs: the output mode chooses the layout")
    }

    @Test
    fun theOutputModesAreCardsAndTheSetupsOwnIsChosen() = inEditor { fixture ->
        val cards = fixture.inspect().filter { it.id.startsWith("setup.editor.mode.") }
        assertEquals(OutputMode.entries.map { "setup.editor.mode.${it.name.lowercase()}" }, cards.map { it.id })
        assertEquals(listOf("setup.editor.mode.stereo"), cards.filter { it.state.selected == true }.map { it.id })
        assertEquals("Stereo, 2.0", fixture.node("setup.editor.mode.stereo").name)
    }

    /** A renderer that cannot draw the mode is greyed, and the engine's reason is written under the chips and on the chip. */
    @Test
    fun aRendererThatCannotDrawTheModeIsGreyedWithItsReasonShown() = inEditor { fixture ->
        val reason = rendererRefusal(OutputMode.STEREO, Renderer.BINAURAL) ?: error("binaural is for headphones")
        val chip = fixture.node("setup.editor.renderer.binaural")
        assertTrue(!chip.enabled)
        assertEquals(reason, chip.state.detail)
        assertTrue(fixture.inspect().any { it.id.startsWith("setup.editor.renderer.note.") && it.name.endsWith(reason) }, "the reason is written, for a person without a pointer")
        assertTrue(fixture.node("setup.editor.renderer.automatic").enabled)
        assertEquals(true, fixture.node("setup.editor.renderer.automatic").state.selected)

        fixture.press("setup.editor.renderer.binaural")
        assertEquals(true, fixture.node("setup.editor.renderer.automatic").state.selected, "pressing a greyed chip chooses nothing")

        fixture.press("setup.editor.renderer.dbap")
        assertEquals(true, fixture.node("setup.editor.renderer.dbap").state.selected)
        fixture.press("setup.editor.mode.headphones")
        assertTrue(!fixture.node("setup.editor.renderer.dbap").enabled, "and a mode that cannot draw it greys it")
        assertEquals(true, fixture.node("setup.editor.renderer.automatic").state.selected, "the setup falls back to Automatic")
        assertTrue(fixture.node("setup.editor.renderer.binaural").enabled)
    }

    @Test
    fun headphonesHaveNoRoomAndNoSpeakersToPlace() = inEditor("Headphones") { fixture ->
        assertTrue(!fixture.has("setup.editor.room.width") && !fixture.has("setup.editor.speaker.left") && !fixture.has("setup.editor.seat"))
        assertTrue(fixture.inspect().none { it.name == "ROOM" || it.name == "SPEAKER POSITIONS" })
        assertEquals(headTrackers().isNotEmpty(), fixture.has("setup.editor.tracker.off"), "head tracking is offered where the platform has a tracker")
        assertEquals(false, fixture.node("setup.editor.default").enabled)
    }

    @Test
    fun speakersDoNotOfferHeadTracking() = inEditor { fixture ->
        assertTrue(!fixture.has("setup.editor.tracker.off"))
    }

    @Test
    fun calibrationIsFoldedAwayUntilAsked() = inEditor { fixture ->
        assertEquals("Calibration: Off", fixture.said("setup.editor.calibration"))
        assertTrue(!fixture.has("setup.editor.calibration.off"))
        fixture.press("setup.editor.calibration")
        assertTrue(fixture.has("setup.editor.calibration.off") && fixture.has("setup.editor.calibration.laptop"))
    }

    @Test
    fun theEditorShowsEachSpeakersBearingFromTheSeat() = inEditor { fixture ->
        assertEquals("-30", fixture.bearingOf("left"), "the stereo pair stands 30° each side, as the standard has it")
        val desk = fixture.saved("Desk")
        val left = setupBearings(desk, atrium.engine.setupSpeakers(desk, ChannelMode.STEREO)).first { it.channel == SpeakerChannel.LEFT }
        assertEquals(bearingText(left), fixture.said("setup.editor.readout"))
        assertTrue(fixture.said("setup.editor.readout").startsWith("L · 30° left · "), fixture.said("setup.editor.readout"))
        assertEquals("Left speaker", fixture.said("setup.editor.speaker-name"))
        assertTrue(fixture.has("setup.editor.speaker.left") && fixture.has("setup.editor.speaker.right") && fixture.has("setup.editor.seat"))
        assertTrue(!fixture.has("setup.editor.speaker.centre"))
    }

    /** Required: positions are kept for each layout, so choosing another output mode and back finds the speakers where they were put. */
    @Test
    fun positionsSurviveAnOutputModeSwitch() = inEditor { fixture ->
        val before = fixture.bearingOf("right")
        fixture.drag("setup.editor.speaker.right", 20.0, -40.0)
        val moved = fixture.bearingOf("right")
        assertNotEquals(before, moved)

        fixture.press("setup.editor.mode.surround51")
        assertTrue(fixture.has("setup.editor.speaker.centre") && fixture.has("setup.editor.speaker.left_surround"), "5.1 has its six")
        assertEquals("30", fixture.bearingOf("right"), "5.1 stands at its own standard places, not where stereo was moved")
        fixture.drag("setup.editor.speaker.centre", 30.0, 0.0)
        val centre = fixture.bearingOf("centre")

        fixture.press("setup.editor.mode.stereo")
        assertTrue(!fixture.has("setup.editor.speaker.centre"))
        assertEquals(moved, fixture.bearingOf("right"), "stereo kept where its right was put")
        fixture.press("setup.editor.mode.surround51")
        assertEquals(centre, fixture.bearingOf("centre"), "and so did 5.1 its centre")

        fixture.press("setup.editor.mode.stereo")
        fixture.press("setup.editor.save")
        fixture.until("kept") { !fixture.has("setup.editor.save") }
        assertEquals(setOf(ChannelMode.STEREO, ChannelMode.SURROUND51), fixture.saved("Desk").placements.map { it.layout }.toSet(), "both layouts kept their placements")
        assertEquals(OutputMode.STEREO, fixture.saved("Desk").outputMode)
    }

    /** Moving a speaker writes the placement of the layout in force and no other. */
    @Test
    fun movingASpeakerWritesOnlyTheCurrentLayout() = inEditor { fixture ->
        fixture.drag("setup.editor.speaker.left", -20.0, 20.0)
        fixture.press("setup.editor.save")
        fixture.until("kept") { !fixture.has("setup.editor.save") }
        assertEquals(listOf(ChannelMode.STEREO), fixture.saved("Desk").placements.map { it.layout })
    }

    @Test
    fun aSpeakerIsHeldInsideTheRoom() = inEditor { fixture ->
        fixture.drag("setup.editor.speaker.right", 900.0, 0.0)
        val width = fixture.saved("Desk").room.width
        fixture.press("setup.editor.save")
        fixture.until("kept") { !fixture.has("setup.editor.save") }
        val right = fixture.saved("Desk").placements.single().speakers.first { it.channel == SpeakerChannel.RIGHT }
        assertEquals(width / 2, right.position.x, "at the wall")
    }

    /** The standard's places are measured from the seat, so a seat dragged takes the speakers that are not placed by hand with it. */
    @Test
    fun theSeatMovesAndTakesTheSpeakersAtTheStandardsPlacesWithIt() = inEditor { fixture ->
        val seat = fixture.node("setup.editor.seat")
        val left = fixture.node("setup.editor.speaker.left")
        fixture.drag("setup.editor.seat", -40.0, 10.0)
        assertTrue(fixture.node("setup.editor.seat").rect.centreX < seat.rect.centreX - 20)
        assertTrue(fixture.node("setup.editor.speaker.left").rect.centreX < left.rect.centreX - 20, "the left speaker came along")
        assertEquals("-30", fixture.bearingOf("left"), "and stands at the same bearing from it")
    }

    /** A speaker placed by hand stays where it was put, so the seat moving changes how it is heard. */
    @Test
    fun aSpeakerPlacedByHandIsHeardFromTheNewSeat() = inEditor { fixture ->
        fixture.drag("setup.editor.speaker.left", -10.0, 10.0)
        val before = fixture.bearingOf("left")
        fixture.drag("setup.editor.seat", -40.0, 10.0)
        assertNotEquals(before, fixture.bearingOf("left"))
    }

    @Test
    fun theBearingAndTheDistanceAreFieldsThatMoveTheSpeaker() = inEditor { fixture ->
        // The desk's room is small and a speaker is held inside it: a larger room lets the numbers typed be the numbers read back.
        fixture.replaceText("setup.editor.room.width", "6")
        fixture.replaceText("setup.editor.room.depth", "6")
        fixture.press("setup.editor.speaker.left")
        val plan = fixture.node("setup.editor.speaker.left")
        fixture.replaceText("setup.editor.bearing", "-50")
        assertEquals("-50", fixture.detail("setup.editor.bearing"), "kept as typed")
        assertTrue(fixture.said("setup.editor.readout").startsWith("L · 50° left"), fixture.said("setup.editor.readout"))
        assertTrue(fixture.node("setup.editor.speaker.left").rect.centreX < plan.rect.centreX, "the speaker moved on the plan")
        fixture.replaceText("setup.editor.distance", "1.5")
        assertTrue(fixture.said("setup.editor.readout").endsWith("1.5 m"), fixture.said("setup.editor.readout"))
    }

    @Test
    fun theRoomIsFieldsAndSharedByEveryLayout() = inEditor { fixture ->
        fixture.replaceText("setup.editor.room.width", "4")
        fixture.press("setup.editor.mode.quad")
        assertEquals("4", fixture.detail("setup.editor.room.width"), "choosing another layout leaves the room as it is")
        fixture.press("setup.editor.save")
        fixture.until("kept") { !fixture.has("setup.editor.save") }
        assertEquals(4f, fixture.saved("Desk").room.width)
    }

    @Test
    fun savingIsNotOfferedUntilSomethingChangedAndDiscardTakesItBack() = inEditor { fixture ->
        assertEquals(false, fixture.node("setup.editor.save").enabled)
        assertEquals(false, fixture.node("setup.editor.discard").enabled)
        fixture.replaceText("setup.editor.name", "Desk 3")
        assertEquals(true, fixture.node("setup.editor.save").enabled)
        assertEquals(true, fixture.node("setup.editor.discard").enabled)
        fixture.press("setup.editor.discard")
        assertEquals("Desk", fixture.detail("setup.editor.name"))
        assertEquals(false, fixture.node("setup.editor.save").enabled)
        assertEquals("Desk", fixture.saved("Desk").name)
    }

    @Test
    fun savingRenamesInPlaceAndReturnsToTheList() = inEditor { fixture ->
        fixture.replaceText("setup.editor.name", "Desk 3")
        fixture.press("setup.editor.save")
        fixture.until("the list") { fixture.has("setups.row.Desk 3") }
        assertEquals(listOf("Headphones", "Desk 3"), fixture.app.session.output.setups.map { it.name })
    }

    @Test
    fun aNameAnotherSetupHasIsRefusedWithoutKeepingAnything() = inEditor { fixture ->
        fixture.replaceText("setup.editor.name", "Headphones")
        fixture.press("setup.editor.save")
        assertEquals("Another setup is called Headphones.", fixture.said("setup.editor.failure"))
        assertEquals(listOf("Headphones", "Desk"), fixture.app.session.output.setups.map { it.name })
    }

    @Test
    fun aRoomFieldThatIsNotANumberIsRefused() = inEditor { fixture ->
        fixture.replaceText("setup.editor.room.depth", "abc")
        assertEquals(true, fixture.node("setup.editor.save").enabled, "the text is a change, and Save says what is wrong with it")
        fixture.press("setup.editor.save")
        assertEquals("Depth must be a number of metres.", fixture.said("setup.editor.failure"))
    }

    @Test
    fun leavingWithChangesAsksFirst() = inEditor { fixture ->
        fixture.replaceText("setup.editor.name", "Desk 3")
        fixture.press("setup.editor.back")
        assertEquals("Discard your changes?", fixture.said("setup.editor.leave.question"))
        fixture.press("setup.editor.leave.cancel")
        assertTrue(fixture.has("setup.editor.name"), "still editing")
        fixture.press("setup.editor.back")
        fixture.press("setup.editor.leave.confirm")
        assertTrue(fixture.has("setups.new"))
        assertEquals("Desk", fixture.saved("Desk").name)
    }

    @Test
    fun defaultSetupPutsTheLayoutsSpeakersBackAtTheStandardsPlaces() = inEditor { fixture ->
        assertEquals(false, fixture.node("setup.editor.default").enabled, "already at the standard's places")
        val standard = fixture.bearingOf("right")
        fixture.drag("setup.editor.speaker.right", 30.0, -30.0)
        assertEquals(true, fixture.node("setup.editor.default").enabled)
        assertNotEquals(standard, fixture.bearingOf("right"))
        fixture.press("setup.editor.default")
        assertEquals(standard, fixture.bearingOf("right"))
        assertEquals(false, fixture.node("setup.editor.default").enabled)
    }

    /** A speaker can only be heard from the setup in use, as saved: each other case says what to do. */
    @Test
    fun aSpeakerIsTestedOnlyWhereItCanBeHeard() = inEditor { fixture ->
        assertEquals(false, fixture.node("setup.editor.test").enabled)
        assertEquals("Choose this setup on Now playing to hear each speaker.", fixture.detail("setup.editor.test"))
        assertTrue(fixture.inspect().any { it.id == "setup.editor.test-note" && it.name == "Choose this setup on Now playing to hear each speaker." })
    }

    @Test
    fun theTestSpeakerButtonPlaysTheSelectedSpeakerOfTheSetupInUse() = inEditor(inUse = true) { fixture ->
        fixture.press("setup.editor.speaker.right")
        assertEquals(true, fixture.node("setup.editor.test").enabled)
        fixture.press("setup.editor.test")
        assertEquals(listOf(Command.OutputTestSpeaker(SpeakerChannel.RIGHT)), fixture.sent<Command.OutputTestSpeaker>())
        assertEquals("Playing from the right speaker.", fixture.said("setup.editor.test-note"))

        fixture.drag("setup.editor.speaker.right", 20.0, -20.0)
        assertEquals(false, fixture.node("setup.editor.test").enabled)
        assertEquals("Save to hear the speakers where you put them.", fixture.detail("setup.editor.test"))
        assertEquals(1, fixture.sent<Command.OutputTestSpeaker>().size)
    }

    /** The setup in use plays the moment Save is pressed; the engine's refusal is shown and nothing is kept. */
    @Test
    fun savingTheSetupInUsePlaysItAndAnEngineRefusalIsShown() = inEditor(inUse = true) { fixture ->
        fixture.press("setup.editor.calibration")
        fixture.press("setup.editor.calibration.laptop")
        fixture.engine.refusal = EngineException.Audio("the Left speaker is outside the room")
        fixture.press("setup.editor.save")
        fixture.until("the reason") { fixture.has("setup.editor.failure") }
        assertEquals("the Left speaker is outside the room", fixture.said("setup.editor.failure"))
        assertEquals(null, fixture.saved("Desk").calibration, "not kept")
        assertTrue(fixture.has("setup.editor.name"), "the editor stays open")

        fixture.engine.refusal = null
        fixture.press("setup.editor.save")
        fixture.until("the list") { fixture.has("setups.new") }
        assertEquals(80f, fixture.saved("Desk").calibration)
        assertEquals(Command.OutputListen(fixture.saved("Desk"), null), fixture.sent<Command.OutputListen>().last())
    }

    @Test
    fun savingASetupThatIsNotInUseLeavesTheEngineAlone() = inEditor { fixture ->
        fixture.replaceText("setup.editor.name", "Desk 3")
        fixture.press("setup.editor.save")
        fixture.until("the list") { fixture.has("setups.new") }
        assertTrue(fixture.sent<Command.OutputListen>().isEmpty())
    }
}
