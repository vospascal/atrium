package atrium.app.session

import atrium.engine.ChannelMode
import atrium.engine.HeadTracker
import atrium.engine.ListeningSetup
import atrium.engine.OutputMode
import atrium.engine.PlacedSpeaker
import atrium.engine.Renderer
import atrium.engine.Room
import atrium.engine.RoomPoint
import atrium.engine.SpeakerChannel
import atrium.engine.SpeakerPlacement
import atrium.engine.setupForHeadphones
import atrium.engine.setupForSpeakers
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The saved setups as text: every setup comes back as it was, and text that is not ours is left alone, never a crash. */
class SetupCodecTest {
    private val desk = setupForSpeakers("Desk", OutputMode.STEREO, Room(2.5f, 2f, 2.4f))
    private val living = setupForSpeakers("Living room", OutputMode.SURROUND51, Room(5.5f, 6.25f, 2.6f)).copy(
        renderer = Renderer.WORLD_LOCKED,
        calibration = 82f,
        placements = listOf(
            SpeakerPlacement(
                ChannelMode.STEREO,
                listOf(PlacedSpeaker(SpeakerChannel.LEFT, RoomPoint(-1f, 2f, 1.2f)), PlacedSpeaker(SpeakerChannel.RIGHT, RoomPoint(1f, 2f, 1.2f))),
            ),
            SpeakerPlacement(ChannelMode.QUAD, emptyList()),
        ),
    )
    private val phones = setupForHeadphones("AirPods").copy(calibration = 100f, headTracker = HeadTracker.AIR_PODS)

    @Test
    fun everySetupIsReadBackAsItWas() {
        val setups = listOf(setupForHeadphones("Headphones"), desk, living, phones)
        assertEquals(setups, decodeSetups(encodeSetups(setups)))
    }

    /** A layout placed by hand is kept apart from the others: each layout comes back with its own speakers. */
    @Test
    fun eachLayoutsPlacementIsKeptApart() {
        val back = decodeSetups(encodeSetups(listOf(living)))!!.single()
        assertEquals(listOf(ChannelMode.STEREO, ChannelMode.QUAD), back.placements.map { it.layout })
        assertEquals(2, back.placements[0].speakers.size)
        assertEquals(0, back.placements[1].speakers.size)
    }

    /** A name is whatever the person typed: a backslash, a line break and a trailing space must not break the lines. */
    @Test
    fun anAwkwardNameSurvives() {
        val awkward = desk.copy(name = "Pascal's \\ desk\nsecond line \r ")
        assertEquals(listOf(awkward, living), decodeSetups(encodeSetups(listOf(awkward, living))))
    }

    /** Positions are floats of metres: what is dragged to is kept to the last bit, not rounded for the text. */
    @Test
    fun aDraggedPositionIsKeptExactly() {
        val moved = living.copy(
            placements = listOf(SpeakerPlacement(ChannelMode.STEREO, listOf(PlacedSpeaker(SpeakerChannel.LEFT, RoomPoint(0.1f + 0.2f, -1.2345678f, 1.2f))))),
        )
        assertEquals(listOf(moved), decodeSetups(encodeSetups(listOf(moved))))
    }

    @Test
    fun noSetupsIsAnEmptyListAndNotNothing() {
        assertEquals(emptyList(), decodeSetups(encodeSetups(emptyList())))
    }

    @Test
    fun textThatIsNotOursIsNothing() {
        assertNull(decodeSetups(null))
        assertNull(decodeSetups(""))
        assertNull(decodeSetups("HRTF/STEREO"))
        assertNull(decodeSetups("atrium listening setups 2\nsetup X\nend"))
        assertNull(decodeSetups("atrium output setups 1\nsetup X\nend"), "the old format is not read: no compatibility")
        assertNull(decodeSetups("{\"setups\": []}"))
        assertNull(decodeSetups("\u0000\u0001garbage\n\n\n"))
    }

    /** A block that makes no sense is left out and the others are kept: one bad number must not lose the other setups. */
    @Test
    fun aBadBlockIsLeftOutAndTheOthersKept() {
        val ok = "mode STEREO\nrenderer AUTOMATIC\nroom 3 3 2.5\nseat 0 0 1\n"
        val text = encodeSetups(listOf(desk)) +
            "setup Broken\nmode STEREO\nrenderer AUTOMATIC\nroom three 3 2.5\nseat 0 0 1\nend\n" +
            "setup Not a number\nmode STEREO\nrenderer AUTOMATIC\nroom 3 3 2.5\nseat 0 0 NaN\nend\n" +
            "setup Unknown mode\nmode SEVEN_ONE\nrenderer AUTOMATIC\nroom 3 3 2.5\nseat 0 0 1\nend\n" +
            "setup Missing seat\nmode STEREO\nrenderer AUTOMATIC\nroom 3 3 2.5\nend\n" +
            "setup Stray line\n${ok}surprise\nend\n" +
            "setup Speaker before placement\n${ok}speaker LEFT 0 1 1\nend\n" +
            "setup Placed twice\n${ok}placement STEREO\nplacement STEREO\nend\n" +
            "setup\n${ok}end\n" +
            encodeSetups(listOf(living)).lines().drop(1).joinToString("\n")
        assertEquals(listOf(desk, living), decodeSetups(text))
    }

    /** A block cut off before its end (a write that did not finish) is not a setup. */
    @Test
    fun aBlockWithoutAnEndIsDropped() {
        val cut = encodeSetups(listOf(desk, living)).substringBeforeLast("end\n")
        assertEquals(listOf(desk), decodeSetups(cut))
    }

    /** A name is how a setup is told from another, so a second block with a name already kept is dropped. */
    @Test
    fun aNameIsKeptOnce() {
        val twice = encodeSetups(listOf(desk, desk.copy(room = Room(9f, 9f, 9f))))
        assertEquals(listOf(desk), decodeSetups(twice))
    }

    @Test
    fun theFirstStartOffersHeadphonesAndADesk() {
        val defaults: List<ListeningSetup> = defaultSetups()
        assertEquals(listOf("Headphones", "Desk"), defaults.map { it.name })
        assertEquals(OutputMode.HEADPHONES, defaults[0].outputMode)
        assertEquals(OutputMode.STEREO, defaults[1].outputMode)
        assertEquals(Room(2.5f, 2f, 2.4f), defaults[1].room)
        assertTrue(defaults.all { it.renderer == Renderer.AUTOMATIC && it.placements.isEmpty() })
        assertNotNull(decodeSetups(encodeSetups(defaults)))
    }
}
