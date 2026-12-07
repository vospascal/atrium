package atrium.app.session

import atrium.engine.Bout
import atrium.engine.Command
import atrium.engine.EmitterKind
import atrium.engine.EngineException
import atrium.engine.Position
import atrium.engine.SceneDescription
import atrium.engine.SceneKind
import atrium.engine.SourceDescription
import atrium.engine.Take
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * What [Session] sends the engine for what a panel does: the command, with the sound named by its
 * id, and the gesture that makes a drag one undo step. The engine records; what it keeps is its own.
 */
class SessionCommandsTest {
    private fun sound(id: String, slot: UShort) = SourceDescription(
        id, slot, 360f, -60f, id.replaceFirstChar { it.uppercase() }, null, "#ff6b35", Position(0f, 0f, 0f), 65f, 1f, EmitterKind.OBJECT, null,
        0f, 360f, Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), emptyList(), false, false,
    )

    private val frog = sound("frog", 3u)
    private val robin = sound("robin", 1u)
    private val described = SceneDescription(SceneKind.NATURE, null, 60f, 60f, 20f, 50f, Position(0f, 0f, 0f), listOf(frog, robin), emptyList(), emptyList())

    private fun session(engine: RecordingEngine) = Session(Memory()).apply {
        this.engine = engine
        description = engine.scene()
    }

    /** A sound is named by its id, never its slot: the slot changes when a place is set or an edit undone. */
    @Test
    fun aSoundIsNamedByItsId() {
        val engine = RecordingEngine(described)
        session(engine).level(frog.id, 50f)
        assertEquals(listOf<Pair<Command, String?>>(Command.SoundLevel("frog", 50f) to null), engine.calls)
    }

    /** One drag of a slider is one gesture and the next drag another, so two drags are two undo steps; a click is its own step. */
    @Test
    fun aDragIsOneGestureAndTwoDragsAreTwo() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        session.gestures.begin()
        listOf(50f, 51f, 52f).forEach { session.level(frog.id, it) }
        session.gestures.end()
        session.gestures.begin()
        session.level(frog.id, 40f)
        session.gestures.end()
        session.level(frog.id, 30f)
        val gestures = engine.calls.map { it.second }
        assertEquals(1, gestures.take(3).toSet().size)
        assertNotNull(gestures[0])
        assertNotEquals(gestures[2], gestures[3])
        assertNull(gestures[4])
    }

    /** Edits of another sound or another kind in one gesture are named apart, so the engine never joins them. */
    @Test
    fun editsOfAnotherSoundOrKindAreNamedApart() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        session.gestures.begin()
        session.level(frog.id, 50f)
        session.level(robin.id, 50f)
        session.size(frog.id, .5f)
        session.gestures.end()
        assertEquals(3, engine.calls.map { it.second }.toSet().size)
    }

    /** Moving several sounds is one step per drag or key press: the sounds of one call share a gesture, another call has its own. */
    @Test
    fun movingSeveralSoundsIsOneStepPerPress() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        val places = mapOf("frog" to Position(1f, 0f, 0f), "robin" to Position(2f, 0f, 0f))
        session.move(places)
        session.move(places)
        val gestures = engine.calls.map { it.second }
        assertEquals(4, gestures.size)
        assertEquals(gestures[0], gestures[1], "both sounds of one press share its gesture")
        assertEquals(gestures[2], gestures[3])
        assertNotEquals(gestures[1], gestures[2], "the next press is another step")
        assertEquals(listOf(Command.SoundPosition("frog", places.getValue("frog")), Command.SoundPosition("robin", places.getValue("robin"))), engine.calls.take(2).map { it.first })
    }

    /** Taking sounds out is one step however many. */
    @Test
    fun removingSeveralSoundsIsOneStep() {
        val engine = RecordingEngine(described)
        session(engine).remove(listOf(frog, robin))
        assertEquals(listOf(Command.SoundRemove("frog"), Command.SoundRemove("robin")), engine.calls.map { it.first })
        assertEquals(1, engine.calls.map { it.second }.toSet().size)
        assertNotNull(engine.calls.first().second)
    }

    /** An ear sends the engine the mute by id, and the mute is read back from the engine's description: pressed again it lets the sound back. */
    @Test
    fun anEarMutesBySoundIdAndTheMuteIsTheEngines() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        session.toggleMute(listOf(frog))
        assertEquals(listOf<Pair<Command, String?>>(Command.SoundMute("frog", true) to null), engine.calls)
        assertEquals(listOf(true, false), session.description!!.sources.map { it.muted })
        session.toggleMute(session.description!!.sources.filter { it.id == "frog" })
        assertEquals(Command.SoundMute("frog", false), engine.calls.last().first)
        assertEquals(listOf(false, false), session.description!!.sources.map { it.muted })
    }

    /** A folder's ear mutes the whole branch, a half-muted one first, and brings it all back when all are muted. */
    @Test
    fun aFoldersEarMutesItsWholeBranch() {
        val engine = RecordingEngine(described.copy(sources = listOf(frog.copy(muted = true), robin)))
        val session = session(engine)
        session.toggleMute(session.description!!.sources)
        assertEquals(listOf(Command.SoundMute("robin", true)), engine.calls.map { it.first }, "only the one that was not muted is told")
        assertEquals(listOf(true, true), session.description!!.sources.map { it.muted })
        session.toggleMute(session.description!!.sources)
        assertEquals(listOf(false, false), session.description!!.sources.map { it.muted })
    }

    /** Hearing alone silences the rest and lets even a muted one sound; letting go gives the ears back as they were. */
    @Test
    fun hearingAloneBorrowsTheMuteAndGivesItBack() {
        val engine = RecordingEngine(described.copy(sources = listOf(frog.copy(muted = true), robin)))
        val session = session(engine)
        session.hearAlone(setOf("frog"))
        assertEquals(listOf(false, true), session.description!!.sources.map { it.muted }, "the frog sounds, the robin is silenced")
        session.hearAlone(setOf("frog"))
        assertEquals(2, engine.calls.size, "the same sounds again send nothing")
        session.hearAlone(emptySet())
        assertEquals(listOf(true, false), session.description!!.sources.map { it.muted }, "the frog's own ear is back")
        session.hearAlone(emptySet())
        assertEquals(4, engine.calls.size, "nothing is heard alone, so nothing is told")
    }

    /** Taking away a sound that was heard alone lets the others sound again, as its ear would have. */
    @Test
    fun removingTheSoundHeardAloneGivesTheOthersBack() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        session.hearAlone(setOf("frog"))
        assertEquals(listOf(false, true), session.description!!.sources.map { it.muted })
        session.remove(listOf(frog))
        assertTrue(engine.calls.contains(Command.SoundMute("robin", false) to null), "the robin sounds again: ${engine.calls}")
    }

    /** A mute made another way, as the control channel's `engine.execute` does, shows once the app takes over what the engine says. */
    @Test
    fun aMuteMadeElsewhereShowsAfterTheSync() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        engine.execute(Command.SoundMute("robin", true))
        assertEquals(listOf(false, false), session.description!!.sources.map { it.muted }, "not before it looks")
        session.syncWithEngine()
        assertEquals(listOf(false, true), session.description!!.sources.map { it.muted })
    }

    /** A control asks the engine whether its command can run, and the answer, with its reason, is kept until the scene or its steps change. */
    @Test
    fun aControlAsksTheEngineAndTheAnswerIsKeptUntilTheSceneChanges() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        session.history = engine.history(atrium.engine.Document.SCENE)
        val undo = Command.EditUndo(atrium.engine.Document.SCENE)
        assertEquals(atrium.engine.Availability(false, "there is nothing to undo"), session.can(undo))
        session.level("frog", 50f)
        assertEquals(atrium.engine.Availability(true, null), session.can(undo), "a step now: asked again")

        val add = Command.SoundAdd("sources/creatures/frog.yaml", null)
        engine.unavailable = { if (it == add) "all 16 voices are in use" else null }
        assertEquals(atrium.engine.Availability(false, "all 16 voices are in use"), session.can(add))
        engine.unavailable = { null }
        assertEquals(false, session.can(add).enabled, "kept: nothing the answer depends on has changed")
        // Taking over an equal description changes nothing; one that differs is a changed scene.
        session.description = engine.scene()
        assertEquals(false, session.can(add).enabled, "the scene is the same, so the answer is kept")
        session.description = engine.scene().copy(temperatureC = 21f)
        assertEquals(true, session.can(add).enabled, "asked again after the scene changed")
    }

    /** The steps and whether the scene is unsaved are the engine's, read after each edit. */
    @Test
    fun theStepsAndUnsavedAreTheEngines() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        assertTrue(!session.unsaved)
        session.level(frog.id, 50f)
        assertTrue(session.unsaved)
        assertEquals(listOf("step 1"), session.history!!.undoable)
    }

    /** A refusal is kept, in the engine's words, for the top bar; the next edit that works clears it. */
    @Test
    fun aRefusalIsKeptAndClearedByTheNextEdit() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        engine.refusal = EngineException.Refused("a sound called ghost is not in the scene")
        session.level("ghost", 50f)
        assertEquals("a sound called ghost is not in the scene", session.refusal)
        engine.refusal = null
        session.level(frog.id, 50f)
        assertNull(session.refusal)
    }

    /** A full queue is not an error: the next command catches up. */
    @Test
    fun aFullQueueIsDroppedQuietly() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        engine.refusal = EngineException.CommandQueueFull("full")
        session.level(frog.id, 50f)
        assertNull(session.refusal)
    }
}
