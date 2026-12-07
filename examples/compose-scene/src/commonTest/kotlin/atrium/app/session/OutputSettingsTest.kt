package atrium.app.session

import atrium.app.ScratchSettings
import atrium.engine.Command
import atrium.engine.EngineException
import atrium.engine.HeadTracker
import atrium.engine.OutputMode
import atrium.engine.Position
import atrium.engine.Room
import atrium.engine.SceneDescription
import atrium.engine.SceneFile
import atrium.engine.SceneKind
import atrium.engine.SpeakerChannel
import atrium.engine.setupForHeadphones
import atrium.engine.setupForSpeakers
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The listening setups a person keeps and what choosing one does: kept across starts, sent to the engine that
 * plays with where the sound goes, refused with the engine's reason, and handed to the next scene as it is built.
 * The engine records.
 */
class OutputSettingsTest {
    private val described = SceneDescription(SceneKind.NATURE, null, 60f, 60f, 20f, 50f, Position(0f, 0f, 0f), emptyList(), emptyList(), emptyList())
    private val living = setupForSpeakers("Living room", OutputMode.SURROUND51, Room(5f, 6f, 2.6f))
    private val denon = PlayOn("192.168.1.3:7000", "Denon AVR-X2800H")
    private val appleTv = PlayOn("192.168.1.5:7000", "Living Room")
    private var playing: RecordingEngine? = null
    private var rebuilt = 0
    private val trackers = mutableListOf<HeadTracker?>()

    /** Work runs where it is asked for (Unconfined), so a switch that would take seconds is done when the call returns. */
    private fun settings(store: ScratchSettings = ScratchSettings()) = OutputSettings(
        store,
        CoroutineScope(Dispatchers.Unconfined),
        engineOf = { playing },
        tell = { playing?.execute(it) },
        rebuilt = { rebuilt++ },
        followTracker = { trackers += it },
    )

    private fun RecordingEngine.listens() = calls.map { it.first }.filterIsInstance<Command.OutputListen>()

    @Test
    fun aFirstStartHasHeadphonesAndADeskPlayingOnThisComputer() {
        val settings = settings()
        assertEquals(listOf("Headphones", "Desk"), settings.setups.map { it.name })
        assertEquals("Headphones", settings.selected.name)
        assertNull(settings.playOn)
        assertNull(settings.playing)
        assertNull(settings.playingOn)
    }

    @Test
    fun textThatCannotBeReadIsTheDefaultsAgain() {
        val store = ScratchSettings(mapOf("listening.setups" to "not ours at all", "listening.setup" to "Desk"))
        val settings = settings(store)
        assertEquals(listOf("Headphones", "Desk"), settings.setups.map { it.name })
        assertEquals("Desk", settings.selected.name)
    }

    /** What the first version of this stored (under other keys) is not read: there is no compatibility. */
    @Test
    fun theOldKeysAreNotRead() {
        val store = ScratchSettings(mapOf("output.setups" to "atrium output setups 1\nsetup Old\nend\n", "output.setup" to "Old"))
        val settings = settings(store)
        assertEquals(listOf("Headphones", "Desk"), settings.setups.map { it.name })
    }

    @Test
    fun aChoiceOfASetupThatIsGoneIsTheFirst() {
        val settings = settings(ScratchSettings(mapOf("listening.setup" to "Nowhere")))
        assertEquals("Headphones", settings.selected.name)
    }

    /** With nothing playing a choice is only kept, for the next scene and the next start. */
    @Test
    fun aChoiceWithNothingPlayingIsKeptAcrossStarts() {
        val store = ScratchSettings()
        val first = settings(store)
        first.choose(first.setups[1])
        first.chooseReceiver(denon)
        assertEquals("Desk", first.selected.name)
        assertEquals(denon, first.playOn)
        val second = settings(store)
        assertEquals("Desk", second.selected.name, "read back at the next start")
        assertEquals(denon, second.playOn)
        second.chooseReceiver(null)
        assertNull(settings(store).playOn)
    }

    /** Saved setups outlive the app: what was added, edited and removed is what the next start finds. */
    @Test
    fun setupsAreKeptAcrossStarts() {
        val store = ScratchSettings()
        val first = settings(store)
        first.save(living, replacing = null) {}
        first.duplicate("Living room")
        first.save(first.setups.single { it.name == "Desk" }.copy(name = "Study"), replacing = "Desk") {}
        first.delete("Living room 2")
        val second = settings(store)
        assertEquals(listOf("Headphones", "Study", "Living room"), second.setups.map { it.name })
        assertEquals(first.setups, second.setups)
        assertEquals(living, second.setups.last())
    }

    /** Choosing while a scene plays sends the setup with where it goes, and takes over what the engine then says. */
    @Test
    fun choosingWhilePlayingSendsTheSetupAndWhereItGoes() {
        val engine = RecordingEngine(described).also { playing = it }
        val settings = settings()
        val desk = settings.setups[1]
        settings.choose(desk)
        assertEquals(listOf(Command.OutputListen(desk, null)), engine.listens())
        assertEquals(desk, settings.selected)
        assertEquals(desk, settings.playing)
        assertFalse(settings.switching)
        assertNull(settings.failure)
        assertEquals(1, rebuilt, "the scene was built again: read it again")
        assertEquals(Command.OutputCalibration(null), engine.calls.last().first, "and told its calibration again, the new setup's: none")
    }

    /** The Settings page calibrates the setup in use: kept with it across starts, and the playing scene only told, not built again. */
    @Test
    fun calibratingTheSetupInUseKeepsItAndBuildsNothing() {
        val store = ScratchSettings()
        val engine = RecordingEngine(described).also { playing = it }
        val settings = settings(store)
        val headphones = settings.selected
        val desk = settings.setups[1]
        settings.choose(headphones)
        engine.calls.clear()
        rebuilt = 0

        settings.calibrate(100f)
        assertEquals(listOf<Command>(Command.OutputCalibration(100f)), engine.calls.map { it.first })
        assertEquals(0, rebuilt, "a slider drag builds nothing again")
        assertEquals(100f, settings.calibration)
        assertEquals(100f, settings.playing?.calibration, "what plays is that setup, calibrated")
        assertEquals(100f, settings(store).selected.calibration, "kept across starts")
        assertEquals(desk, settings.setups[1], "the other setup keeps its own")

        settings.calibrate(100f)
        assertEquals(1, engine.calls.size, "the same calibration again sends nothing")
        settings.calibrate(null)
        assertEquals(Command.OutputCalibration(null), engine.calls.last().first)
        assertNull(settings(store).selected.calibration)
    }

    @Test
    fun calibratingWithNothingPlayingIsOnlyKept() {
        val store = ScratchSettings()
        val settings = settings(store)
        settings.calibrate(80f)
        assertEquals(80f, settings(store).selected.calibration)
    }

    @Test
    fun theCalibrationOfASetupIsSentAgainAfterABuild() {
        val engine = RecordingEngine(described).also { playing = it }
        val settings = settings()
        val laptop = living.copy(calibration = 80f)
        settings.save(laptop, null) {}
        settings.choose(laptop)
        assertEquals(Command.OutputCalibration(80f), engine.calls.last().first)
        assertEquals(80f, settings.calibration)
        engine.calls.clear()
        settings.followSetup()
        assertEquals(listOf<Command>(Command.OutputCalibration(80f)), engine.calls.map { it.first }, "a scene that starts is told again")
        settings.choose(settings.setups[0])
        assertEquals(Command.OutputCalibration(null), engine.calls.last().first)
        engine.calls.clear()
        settings.followSetup()
        assertTrue(engine.calls.isEmpty(), "with none, a new scene is told nothing")
    }

    @Test
    fun aReceiverIsChosenApartFromTheSetup() {
        val engine = RecordingEngine(described).also { playing = it }
        val settings = settings()
        settings.choose(living.also { settings.save(it, null) {} })
        settings.chooseReceiver(appleTv)
        assertEquals(Command.OutputListen(living, appleTv.address), engine.listens().last(), "the setup is sent as it is, with the receiver beside it")
        assertEquals(appleTv, settings.playOn)
        assertEquals(appleTv, settings.playingOn)
        settings.chooseReceiver(null)
        assertEquals(Command.OutputListen(living, null), engine.listens().last())
        assertNull(settings.playingOn)
    }

    @Test
    fun choosingWhatIsPlayingAlreadyDoesNothing() {
        val engine = RecordingEngine(described).also { playing = it }
        val settings = settings()
        settings.choose(settings.setups[1])
        settings.choose(settings.setups[1])
        settings.chooseReceiver(denon)
        settings.chooseReceiver(denon)
        assertEquals(2, engine.listens().size)
    }

    /** The engine's reason is shown and the choice is not kept: what plays is still what was chosen before. */
    @Test
    fun aRefusedSetupKeepsTheOldChoiceAndSaysWhy() {
        val engine = RecordingEngine(described).also { playing = it }
        val settings = settings()
        settings.choose(settings.setups[1])
        engine.refusal = EngineException.Audio("the Left speaker is outside the room")
        settings.choose(living.also { settings.save(it, null) {} })
        assertEquals("the Left speaker is outside the room", settings.failure)
        assertEquals("Desk", settings.selected.name)
        assertEquals("Desk", settings.playing?.name)
        assertFalse(settings.switching)
        engine.refusal = null
        settings.choose(living)
        assertNull(settings.failure)
        assertEquals("Living room", settings.selected.name)
    }

    /** A receiver that does not answer is refused with the reason, and what played plays on. */
    @Test
    fun aRefusedReceiverKeepsWhatPlayedAndSaysWhy() {
        val engine = RecordingEngine(described).also { playing = it }
        val settings = settings()
        settings.chooseReceiver(denon)
        assertEquals(denon, settings.playingOn)
        engine.refusal = EngineException.Audio("Living Room did not answer")
        settings.chooseReceiver(appleTv)
        assertEquals("Living Room did not answer", settings.failure)
        assertEquals(denon, settings.playOn)
        assertEquals(denon, settings.playingOn)
    }

    @Test
    fun aNewSceneIsBuiltOnTheChosenSetupAndReceiver() {
        val asked = mutableListOf<List<Any?>>()
        val session = Session(
            ScratchSettings(),
            makeEngine = { scene, new, setup, playOn ->
                asked += listOf(scene.path, new?.kind, setup, playOn)
                RecordingEngine(described)
            },
        )
        val first = session.output.setups[0]
        val meadow = SceneFile("meadow", "scenes/meadow.yaml", "Meadow", SceneKind.NATURE, savedByEditor = false, sounds = emptyList())
        session.startEngine(PlayRequest(meadow, 1))
        assertEquals(listOf("scenes/meadow.yaml", null, first, null), asked.last(), "nothing chosen: the first setup, on this computer")
        assertEquals(first, session.output.playing)

        val desk = session.output.setups[1]
        session.output.choose(desk)
        session.output.chooseReceiver(denon)
        session.startEngine(PlayRequest(meadow, 2))
        assertEquals(listOf("scenes/meadow.yaml", null, desk, denon.address), asked.last())
        assertEquals(desk, session.output.playing)
        assertEquals(denon, session.output.playingOn)

        session.startEngine(PlayRequest(meadow, 3, NewScene(SceneKind.LISTENING)))
        assertEquals(listOf("scenes/meadow.yaml", SceneKind.LISTENING, desk, denon.address), asked.last(), "a new scene too")
        assertEquals(3, asked.size, "one build for each start, none to switch after")
    }

    /** A receiver that did not answer at the start is played on this computer by the engine; the app says why and keeps the choice. */
    @Test
    fun aReceiverThatDidNotAnswerAtTheStartIsSaidSoAndKept() {
        val session = Session(
            ScratchSettings(),
            makeEngine = { _, _, _, _ -> RecordingEngine(described).also { it.unanswered = "Living Room did not answer: playing on this computer" } },
        )
        val meadow = SceneFile("meadow", "scenes/meadow.yaml", "Meadow", SceneKind.NATURE, savedByEditor = false, sounds = emptyList())
        session.output.chooseReceiver(appleTv)
        session.startEngine(PlayRequest(meadow, 1))
        assertEquals("Living Room did not answer: playing on this computer", session.output.failure)
        assertNull(session.output.playingOn, "it plays on this computer")
        assertEquals(appleTv, session.output.playOn, "asking again tries it again")
    }

    @Test
    fun aNewSetupIsKeptAtTheEndAndNotChosen() {
        val store = ScratchSettings()
        val settings = settings(store)
        var result: String? = "pending"
        settings.save(living, replacing = null) { result = it }
        assertNull(result)
        assertEquals(listOf("Headphones", "Desk", "Living room"), settings.setups.map { it.name })
        assertEquals(living, settings(store).setups.last(), "kept across starts")
        assertEquals("Headphones", settings.selected.name, "saving does not choose")
    }

    @Test
    fun savingAnEditReplacesInPlaceEvenUnderANewName() {
        val settings = settings()
        settings.save(settings.setups[1].copy(name = "Desk 2"), replacing = "Desk") {}
        assertEquals(listOf("Headphones", "Desk 2"), settings.setups.map { it.name })
    }

    @Test
    fun aRefusedSaveKeepsNothingAndSaysWhy() {
        val settings = settings()
        val reasons = mutableListOf<String?>()
        settings.save(living.copy(name = " "), null) { reasons += it }
        settings.save(living.copy(name = "Headphones"), null) { reasons += it }
        settings.save(settings.setups[1].copy(name = "Headphones"), "Desk") { reasons += it }
        assertEquals(listOf<String?>("Name the setup.", "Another setup is called Headphones.", "Another setup is called Headphones."), reasons)
        assertEquals(2, settings.setups.size)
        settings.save(settings.setups[1].copy(room = Room(3f, 3f, 200f)), "Desk") { reasons += it }
        assertEquals("The room's height must be 0.5 to 100 m, not 200.", reasons.last())
    }

    /** The setup in use is tried on the engine first, and what the engine refuses is not kept. */
    @Test
    fun savingTheSetupInUsePlaysItAndTheEnginesRefusalStopsIt() {
        val engine = RecordingEngine(described).also { playing = it }
        val settings = settings()
        settings.choose(settings.setups[1])
        engine.calls.clear()
        val moved = settings.setups[1].copy(calibration = 90f)
        var result: String? = "pending"
        settings.save(moved, "Desk") { result = it }
        assertNull(result)
        assertEquals(listOf(Command.OutputListen(moved, null)), engine.listens())
        assertEquals(moved, settings.selected)
        assertEquals(moved, settings.playing)
        assertEquals(moved, settings.setups[1])
        assertEquals(Command.OutputCalibration(90f), engine.calls.last().first)

        engine.refusal = EngineException.Audio("speaker on the seat")
        val worse = moved.copy(calibration = 70f)
        settings.save(worse, "Desk") { result = it }
        assertEquals("speaker on the seat", result)
        assertEquals(moved, settings.setups[1], "not kept")
        assertFalse(settings.saving)
    }

    @Test
    fun savingASetupThatIsNotInUseDoesNotTouchTheEngine() {
        val engine = RecordingEngine(described).also { playing = it }
        val settings = settings()
        settings.choose(settings.setups[0])
        engine.calls.clear()
        settings.save(settings.setups[1].copy(room = Room(4f, 4f, 2.5f)), "Desk") {}
        assertTrue(engine.calls.isEmpty())
    }

    @Test
    fun savingTheSetupInUseWithNothingPlayingIsOnlyKept() {
        val settings = settings()
        val renamed = settings.setups[0].copy(name = "Phones")
        settings.save(renamed, "Headphones") {}
        assertEquals("Phones", settings.selected.name, "still the one chosen, under its new name")
        assertEquals(renamed, settings.setups[0])
    }

    /** The setup in use is what plays: it cannot be forgotten, and the reason is its own words. */
    @Test
    fun theSetupInUseCannotBeDeleted() {
        val settings = settings()
        assertEquals("Headphones is in use: choose another setup first.", settings.deleteRefusal("Headphones"))
        assertNull(settings.deleteRefusal("Desk"))
        settings.delete("Headphones")
        assertEquals(listOf("Headphones", "Desk"), settings.setups.map { it.name }, "refused: nothing was forgotten")
        settings.delete("Desk")
        assertEquals(listOf("Headphones"), settings.setups.map { it.name })
        assertNotNull(settings.selected)
    }

    @Test
    fun aSetupIsRenamedUnlessTheNameIsTaken() {
        val engine = RecordingEngine(described).also { playing = it }
        val settings = settings()
        settings.choose(settings.setups[1])
        engine.calls.clear()
        assertEquals("Another setup is called Headphones.", settings.rename("Desk", "Headphones"))
        assertEquals("Name the setup.", settings.rename("Desk", " "))
        assertNull(settings.rename("Desk", "Desk"))
        assertNull(settings.rename("Desk", "Study"))
        assertEquals(listOf("Headphones", "Study"), settings.setups.map { it.name })
        assertEquals("Study", settings.selected.name, "the one in use keeps being the one in use")
        assertEquals("Study", settings.playing?.name)
        assertTrue(engine.calls.isEmpty(), "the same setup under another name: nothing to build again")
    }

    @Test
    fun aDuplicateStandsBesideItsOriginalUnderANameOfItsOwn() {
        val settings = settings()
        settings.duplicate("Headphones")
        assertEquals(listOf("Headphones", "Headphones 2", "Desk"), settings.setups.map { it.name })
        assertEquals(settings.setups[0].copy(name = "Headphones 2"), settings.setups[1])
        settings.duplicate("Headphones")
        assertEquals(listOf("Headphones", "Headphones 3", "Headphones 2", "Desk"), settings.setups.map { it.name })
        assertEquals("Headphones", settings.selected.name, "a copy is not chosen")
    }

    /** A setup that brings a head tracker has the session follow it as it is chosen. */
    @Test
    fun theHeadTrackerOfTheChosenSetupIsFollowed() {
        val settings = settings()
        val airpods = setupForHeadphones("AirPods").copy(headTracker = HeadTracker.AIR_PODS)
        settings.save(airpods, null) {}
        settings.choose(airpods)
        assertEquals(listOf<HeadTracker?>(HeadTracker.AIR_PODS), trackers)
        settings.choose(settings.setups[1])
        assertEquals(listOf(HeadTracker.AIR_PODS, null), trackers)
    }

    /** Only the engine knows what it can play: the test is its command, and its refusal comes back as the reason. */
    @Test
    fun aTestSoundIsACommandAndARefusalIsTheReason() {
        val settings = settings()
        assertEquals("Play a scene first.", settings.testSpeaker(SpeakerChannel.LEFT))
        val engine = RecordingEngine(described).also { playing = it }
        assertNull(settings.testSpeaker(SpeakerChannel.CENTRE))
        assertEquals(Command.OutputTestSpeaker(SpeakerChannel.CENTRE), engine.calls.single().first)
        engine.refusal = EngineException.Refused("this setup has no Centre speaker")
        assertEquals("this setup has no Centre speaker", settings.testSpeaker(SpeakerChannel.CENTRE))
    }
}
