package atrium.app.player

import atrium.engine.ChannelMode
import atrium.engine.NetworkReceiver
import atrium.engine.OutputMode
import atrium.engine.ReceiverLayout
import atrium.engine.ReceiverProtocol
import atrium.engine.Renderer
import atrium.engine.Room
import atrium.engine.RoomPoint
import atrium.engine.SpeakerChannel
import atrium.engine.rendererRefusal
import atrium.engine.setupBearings
import atrium.engine.setupForHeadphones
import atrium.engine.setupForSpeakers
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The decisions the listening-setup screens make without drawing: words, rules the engine owns, and what moving a speaker does. */
class SetupSummaryTest {
    private val denon = NetworkReceiver(
        "Denon AVR-X2800H", ReceiverProtocol.AIR_PLAY, "Denon AVR-X2800H", listOf(ReceiverLayout.STEREO),
        "AirPlay music input, two channels", true, false, false, "192.168.1.3:7000",
    )
    private val appleTv = NetworkReceiver(
        "Living Room", ReceiverProtocol.AIR_PLAY, "AppleTV5,3", listOf(ReceiverLayout.FIVE_ONE, ReceiverLayout.FOUR_ONE, ReceiverLayout.STEREO),
        "AirPlay video input: a Dolby stream, passed on over HDMI", false, true, true, "192.168.1.5:7000",
    )
    private val surround = setupForSpeakers("Living room", OutputMode.SURROUND51, Room(5f, 6f, 2.6f))
    private val stereo = setupForSpeakers("Desk", OutputMode.STEREO, Room(2.5f, 2f, 2.4f))

    @Test
    fun aSetupReadsAsWhatItIsAndWhetherItIsInUse() {
        assertEquals("Room speakers · 5.1 · In use", setupSummary(surround, inUse = true))
        assertEquals("Room speakers · 2.0", setupSummary(stereo, inUse = false))
        assertEquals("Headphones · In use", setupSummary(setupForHeadphones("Headphones"), inUse = true))
    }

    @Test
    fun theLineUnderTheTitleNamesTheLayoutAndTheRenderer() {
        assertEquals("5.1 surround · Automatic", playingLine(surround, narrowed = false))
        assertEquals("Headphones · Automatic", playingLine(setupForHeadphones("Headphones"), narrowed = false))
        assertEquals("Stereo · DBAP", playingLine(stereo.copy(renderer = Renderer.DBAP), narrowed = false))
    }

    /** A setup cast in stereo is a front pair: the renderer is its own when it can draw a pair, else the one Automatic stands for there. */
    @Test
    fun aNarrowedSetupIsNamedAsTheStereoItIs() {
        assertTrue(playingLine(surround.copy(renderer = Renderer.DBAP), narrowed = true).startsWith("Stereo (cast) · DBAP"))
        val automatic = playingLine(surround, narrowed = true)
        assertTrue(automatic.startsWith("Stereo (cast) · ") && !automatic.endsWith("Automatic"), automatic)
        // A renderer the engine refuses for a pair is not named: the pair's own plays.
        if (rendererRefusal(OutputMode.STEREO, Renderer.VBAP) != null) {
            assertTrue(!playingLine(surround.copy(renderer = Renderer.VBAP), narrowed = true).endsWith("VBAP"))
        }
    }

    /** The engine says which renderer cannot draw a mode; the notes put each reason once, with the renderers it holds against. */
    @Test
    fun aRendererThatCannotDrawTheModeIsGreyedWithItsReason() {
        val notes = rendererNotes(OutputMode.STEREO)
        assertTrue(notes.isNotEmpty(), "some renderer cannot draw stereo")
        val binaural = notes.first { "Binaural" in it.substringBefore(':') }
        assertEquals(rendererRefusal(OutputMode.STEREO, Renderer.BINAURAL), binaural.substringAfter(": "))
        assertTrue(notes.none { "Automatic" in it.substringBefore(':') }, "Automatic draws every mode")
        assertTrue(rendererNotes(OutputMode.HEADPHONES).any { "DBAP" in it.substringBefore(':') }, "speaker panning is not for headphones")
    }

    @Test
    fun theRendererStaysAcrossAModeThatCanDrawItAndIsAutomaticOtherwise() {
        val dbap = surround.copy(renderer = Renderer.DBAP)
        assertEquals(Renderer.DBAP, dbap.asMode(OutputMode.STEREO).renderer)
        assertEquals(Renderer.AUTOMATIC, dbap.asMode(OutputMode.HEADPHONES).renderer, "a speaker renderer cannot play headphones")
        assertEquals(OutputMode.STEREO, dbap.asMode(OutputMode.STEREO).outputMode)
    }

    @Test
    fun theLayoutFollowsTheOutputMode() {
        assertEquals(ChannelMode.SURROUND51, OutputMode.SURROUND51.layout)
        assertEquals(ChannelMode.STEREO21, OutputMode.STEREO21.layout)
        assertNull(OutputMode.HEADPHONES.layout)
        assertNull(OutputMode.SCENES_OWN.layout)
        assertTrue(setupForHeadphones("H").speakersInRoom().isEmpty())
        assertEquals(6, surround.speakersInRoom().size)
    }

    /** Moving a speaker writes that layout's placement alone; the other layouts keep theirs, and a mode never switched to has none. */
    @Test
    fun movingASpeakerWritesOnlyTheCurrentLayout() {
        val moved = surround.withSpeakerAt(SpeakerChannel.LEFT, RoomPoint(-1.5f, 2f, 1f))
        assertEquals(listOf(ChannelMode.SURROUND51), moved.placements.map { it.layout })
        assertTrue(moved.placedByHand())
        val left = moved.speakersInRoom().first { it.channel == SpeakerChannel.LEFT }.position
        assertEquals(-1.5f, left.x)
        assertEquals(2f, left.y)
        assertEquals(surround.speakersInRoom().first { it.channel == SpeakerChannel.LEFT }.position.z, left.z, "it stays as high as it was")
        assertEquals(
            surround.speakersInRoom().filter { it.channel != SpeakerChannel.LEFT },
            moved.speakersInRoom().filter { it.channel != SpeakerChannel.LEFT },
            "the others stand where they stood",
        )
        val inStereo = moved.asMode(OutputMode.STEREO)
        assertTrue(!inStereo.placedByHand(), "stereo was not placed")
        assertEquals(surround.asMode(OutputMode.STEREO).speakersInRoom(), inStereo.speakersInRoom(), "stereo stands at its own standard places")
        assertTrue(inStereo.asMode(OutputMode.SURROUND51).speakersInRoom().first { it.channel == SpeakerChannel.LEFT }.position.x == -1.5f, "back in 5.1 the left stands where it was put")
    }

    @Test
    fun aSpeakerIsHeldInsideTheRoomAndTheDefaultBringsTheStandardBack() {
        val wall = surround.withSpeakerAt(SpeakerChannel.RIGHT, RoomPoint(40f, -40f, 99f))
        val right = wall.speakersInRoom().first { it.channel == SpeakerChannel.RIGHT }.position
        assertEquals(2.5f, right.x)
        assertEquals(-3f, right.y)
        assertTrue(right.z <= 2.6f)
        val back = wall.withDefaultSpeakers()
        assertTrue(!back.placedByHand())
        assertEquals(surround.speakersInRoom(), back.speakersInRoom())
        assertEquals(setupForHeadphones("H"), setupForHeadphones("H").withSpeakerAt(SpeakerChannel.LEFT, RoomPoint(0f, 0f, 0f)))
    }

    @Test
    fun aSmallerRoomMovesTheSeatAndTheSpeakersToItsWalls() {
        val placed = surround.withSpeakerAt(SpeakerChannel.LEFT, RoomPoint(-2.4f, 2.9f, 1f))
        val smaller = placed.inRoom(Room(3f, 3f, 2.6f))
        smaller.placements.flatMap { it.speakers }.forEach { speaker ->
            assertTrue(abs(speaker.position.x) <= 1.5f && abs(speaker.position.y) <= 1.5f, "${speaker.channel} at ${speaker.position}")
        }
        // A size on its way to one (a 0 on the way to 0.8) pulls nothing in.
        val between = placed.inRoom(Room(0f, 3f, 2.6f))
        assertEquals(placed.placements, between.placements)
        assertEquals(0f, between.room.width)
    }

    /** What a person types as a bearing and a distance puts the speaker there, as the engine's own bearing reads it. */
    @Test
    fun aBearingAndADistanceReadBackAsTyped() {
        val centre = surround.speakersInRoom().first { it.channel == SpeakerChannel.LEFT }
        val at = speakerAt(surround, centre, -30f, 2.5f)
        val read = setupBearings(surround.withSpeakerAt(SpeakerChannel.LEFT, at), listOf(centre.copy(position = at))).single()
        assertTrue(abs(read.azimuthDegrees - -30f) < 0.5f, "${read.azimuthDegrees}")
        assertTrue(abs(read.distance - 2.5f) < 0.05f, "${read.distance}")
    }

    @Test
    fun aBearingIsToldAsAListenerChecksIt() {
        val bearings = setupBearings(surround, surround.speakersInRoom())
        val centre = bearingText(bearings.first { it.channel == SpeakerChannel.CENTRE })
        assertTrue(centre.startsWith("C · ahead · "), centre)
        val left = bearingText(bearings.first { it.channel == SpeakerChannel.LEFT })
        assertTrue(left.startsWith("L · 30° left · "), left)
        assertTrue(left.endsWith(" m"), left)
    }

    /** The question is asked before a larger layout is cast as its front pair, by the engine's rule about what a receiver carries. */
    @Test
    fun aReceiverThatPlaysStereoOnlyIsAskedBeforeALargerLayoutIsCastToIt() {
        assertTrue(needsStereoAsk(denon, surround))
        assertTrue(needsStereoAsk(denon, setupForSpeakers("Quad", OutputMode.QUAD, Room(4f, 4f, 2.5f))))
        assertTrue(!needsStereoAsk(denon, stereo), "a pair needs no question")
        assertTrue(!needsStereoAsk(denon, setupForHeadphones("Headphones")), "headphones are sent as a pair")
        assertTrue(!needsStereoAsk(appleTv, surround), "the Apple TV takes 5.1")
        assertEquals("Denon AVR-X2800H plays stereo only. Cast Living room in stereo?", stereoAsk("Denon AVR-X2800H", "Living room"))
    }

    @Test
    fun aReceiverIsDescribedByWhatItCarriesAndWhetherItIsPaired() {
        assertEquals("AirPlay · stereo only", receiverCaption(denon))
        assertEquals("AirPlay · up to 5.1", receiverCaption(appleTv))
        assertEquals("AirPlay · up to 5.1 · not paired", receiverCaption(appleTv.copy(paired = false)))
    }

    @Test
    fun aNameIsMadeUniqueByANumber() {
        assertEquals("Desk", uniqueName("Desk", listOf("Lounge")))
        assertEquals("Desk 2", uniqueName("Desk", listOf("Desk")))
        assertEquals("Desk 3", uniqueName("Desk", listOf("Desk", "Desk 2")))
    }

    @Test
    fun numbersAreReadAsPeopleWriteThem() {
        assertEquals(0.8f, metresIn("0,8"))
        assertEquals(2.5f, metresIn(" 2.5 "))
        assertNull(metresIn("abc"))
        assertNull(metresIn("NaN"))
        assertEquals("3", metres(3f))
        assertEquals("2.5", metres(2.5f))
        assertEquals("1.77", metres(1.773569f), "a dragged seat shows centimetres")
        assertEquals("1.03", metres(1.0282829f))
        assertEquals("2", metres(1.999f))
        assertEquals("-0.05", metres(-0.049f))
        assertEquals("2.50", shownNumber("2.50", 2.5f, ::metres))
        assertEquals("2.6", shownNumber("2.50", 2.6f, ::metres), "it moved since: the value shows")
        assertEquals("2.5", shownNumber(null, 2.5f, ::metres))
        assertEquals("", shownNumber("", 2.5f, ::metres), "an emptied field stays empty while something else is typed")
        assertEquals("-", shownNumber("-", 2.5f, ::metres))
    }

    /** Only the setup in use, while it plays, as saved, has its speakers to play from; each other case says what to do. */
    @Test
    fun aSpeakerIsOnlyTestedWhereItCanBeHeard() {
        assertTrue(speakerTestReason(null, "Living room", surround)!!.contains("play a scene"))
        assertTrue(speakerTestReason(stereo, "Living room", surround)!!.contains("Choose this setup on Now playing"))
        assertTrue(speakerTestReason(surround, null, surround)!!.contains("Choose this setup"), "a new setup is not playing")
        assertEquals("Save to hear the speakers where you put them.", speakerTestReason(surround, "Living room", surround.withSpeakerAt(SpeakerChannel.LEFT, RoomPoint(0f, 0f, 1f))))
        assertNull(speakerTestReason(surround, "Living room", surround))
    }
}
