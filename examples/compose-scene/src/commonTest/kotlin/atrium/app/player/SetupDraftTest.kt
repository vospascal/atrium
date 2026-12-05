package atrium.app.player

import atrium.engine.ChannelMode
import atrium.engine.HeadTracker
import atrium.engine.OutputMode
import atrium.engine.Renderer
import atrium.engine.Room
import atrium.engine.RoomPoint
import atrium.engine.SpeakerChannel
import atrium.engine.setupForSpeakers
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A setup being edited: nothing is kept until Save, the layout follows the output mode, and typed numbers stay as typed. */
class SetupDraftTest {
    private val living = setupForSpeakers("Living room", OutputMode.SURROUND51, Room(5f, 6f, 2.6f))

    private fun draft() = SetupDraft(living, "Living room")

    @Test
    fun nothingIsChangedUntilSomethingIs() {
        val draft = draft()
        assertTrue(!draft.edited)
        assertTrue(!draft.changed)
        draft.rename("Lounge")
        assertTrue(draft.edited && draft.changed)
        draft.discard()
        assertEquals(living, draft.setup)
        assertTrue(!draft.edited)
    }

    @Test
    fun aNewSetupIsAlwaysToBeSavedAsItIsNotKeptYet() {
        val draft = SetupDraft(living, original = null)
        assertTrue(draft.changed)
        assertTrue(!draft.edited)
    }

    /** The required behaviour: positions are per layout, so a switch of mode does not lose where each was placed. */
    @Test
    fun positionsSurviveAnOutputModeSwitch() {
        val draft = draft()
        draft.select(SpeakerChannel.LEFT)
        draft.moveSpeaker(SpeakerChannel.LEFT, RoomPoint(-2f, 2f, 1f))
        val surroundLeft = draft.speakers.first { it.channel == SpeakerChannel.LEFT }.position

        draft.chooseMode(OutputMode.STEREO)
        assertEquals(listOf(SpeakerChannel.LEFT, SpeakerChannel.RIGHT), draft.speakers.map { it.channel })
        draft.moveSpeaker(SpeakerChannel.LEFT, RoomPoint(-1f, 1f, 1f))
        assertEquals(RoomPoint(-1f, 1f, 1f).x, draft.speakers.first { it.channel == SpeakerChannel.LEFT }.position.x)
        assertEquals(setOf(ChannelMode.SURROUND51, ChannelMode.STEREO), draft.setup.placements.map { it.layout }.toSet())

        draft.chooseMode(OutputMode.SURROUND51)
        assertEquals(surroundLeft, draft.speakers.first { it.channel == SpeakerChannel.LEFT }.position, "5.1 kept where its left was put")
        draft.chooseMode(OutputMode.QUAD)
        assertTrue(!draft.setup.placedByHand(), "quad was never placed")
        assertEquals(2, draft.setup.placements.size, "and switching to it wrote nothing")
    }

    @Test
    fun theRoomAndSeatAreSharedByEveryLayout() {
        val draft = draft()
        draft.type(RoomField.Width, "7")
        draft.chooseMode(OutputMode.STEREO)
        assertEquals(7f, draft.setup.room.width)
        draft.moveSeat(RoomPoint(1f, 0f, 9f))
        draft.chooseMode(OutputMode.QUAD)
        assertEquals(1f, draft.setup.seat.x)
        assertEquals(living.seat.z, draft.setup.seat.z, "the ears stay as high as they were")
    }

    @Test
    fun theRendererStaysUnlessTheNewModeCannotDrawIt() {
        val draft = draft()
        draft.chooseRenderer(Renderer.DBAP)
        draft.chooseMode(OutputMode.STEREO)
        assertEquals(Renderer.DBAP, draft.setup.renderer)
        draft.chooseMode(OutputMode.HEADPHONES)
        assertEquals(Renderer.AUTOMATIC, draft.setup.renderer)
    }

    @Test
    fun theCalibrationAndTheTrackerAreChosenAndCleared() {
        val draft = draft()
        draft.chooseCalibration(80f)
        draft.chooseTracker(HeadTracker.AIR_PODS)
        assertEquals(80f, draft.setup.calibration)
        assertEquals(HeadTracker.AIR_PODS, draft.setup.headTracker)
        draft.chooseCalibration(null)
        draft.chooseTracker(null)
        assertNull(draft.setup.calibration)
        assertNull(draft.setup.headTracker)
        assertTrue(!draft.edited, "back to what it was")
    }

    @Test
    fun theSpeakerOfThePanelIsTheOnePressedElseTheFirstOfTheLayout() {
        val draft = draft()
        assertEquals(draft.speakers.first().channel, draft.selected)
        draft.select(SpeakerChannel.RIGHT_SURROUND)
        assertEquals(SpeakerChannel.RIGHT_SURROUND, draft.selected)
        draft.chooseMode(OutputMode.STEREO)
        assertEquals(SpeakerChannel.LEFT, draft.selected, "a layout without the speaker shows its first")
    }

    @Test
    fun aRoomNumberStaysAsTypedWhileItSaysTheSame() {
        val draft = draft()
        draft.type(RoomField.Width, "5,50")
        assertEquals("5,50", draft.text(RoomField.Width))
        assertEquals(5.5f, draft.setup.room.width)
        draft.type(RoomField.Width, "5.")
        assertEquals("5.", draft.text(RoomField.Width))
        draft.type(RoomField.Width, "")
        assertEquals(5f, draft.setup.room.width, "what is not a number yet changes nothing")
        assertEquals("", draft.text(RoomField.Width), "and is left as typed")
        assertEquals("Width must be a number of metres.", draft.textRefusal())
    }

    @Test
    fun aTextThatIsNotANumberIsRefusedAtSave() {
        val draft = draft()
        assertNull(draft.textRefusal())
        draft.type(RoomField.Depth, "abc")
        assertEquals("Depth must be a number of metres.", draft.textRefusal())
        draft.type(RoomField.Depth, "6")
        assertNull(draft.textRefusal())
    }

    @Test
    fun theSeatIsGivenFromTheWallsAndHeldInsideTheRoom() {
        val draft = draft()
        draft.type(RoomField.SeatLeft, "1")
        draft.type(RoomField.SeatFront, "2")
        assertEquals(-1.5f, draft.setup.seat.x)
        assertEquals(1f, draft.setup.seat.y)
        draft.type(RoomField.SeatLeft, "40")
        assertEquals(2.5f, draft.setup.seat.x, "held at the wall")
    }

    @Test
    fun aSmallerRoomPullsTheSpeakersInside() {
        val draft = draft()
        draft.moveSpeaker(SpeakerChannel.LEFT, RoomPoint(-2.4f, 2.9f, 1f))
        draft.type(RoomField.Width, "3")
        draft.type(RoomField.Depth, "3")
        draft.speakers.forEach { assertTrue(abs(it.position.x) <= 1.5f && abs(it.position.y) <= 1.5f, "${it.channel}") }
    }

    @Test
    fun theBearingAndTheDistanceMoveTheSelectedSpeaker() {
        val draft = draft()
        draft.select(SpeakerChannel.LEFT)
        draft.typeBearing("-45")
        assertEquals("-45", draft.bearingText())
        assertTrue(abs(draft.bearing()!!.azimuthDegrees + 45f) < 0.5f)
        draft.typeDistance("2.0")
        assertEquals("2.0", draft.distanceText())
        assertTrue(abs(draft.bearing()!!.distance - 2f) < 0.05f)
        assertTrue(draft.edited)
        assertEquals(listOf(ChannelMode.SURROUND51), draft.setup.placements.map { it.layout })
        draft.typeBearing("°")
        assertEquals("The bearing must be a number.", draft.textRefusal())
    }

    @Test
    fun theDefaultSetupBringsTheStandardBackAndForgetsWhatWasTyped() {
        val draft = draft()
        draft.select(SpeakerChannel.LEFT)
        draft.typeBearing("-45")
        draft.useDefaultSpeakers()
        assertTrue(!draft.setup.placedByHand())
        assertEquals("-30", draft.bearingText())
        assertNull(draft.textRefusal())
    }
}
