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
        0f, 360f, Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), emptyList(), false,
    )

    private val frog = sound("frog", 3u)
    private val robin = sound("robin", 1u)
    private val described = SceneDescription(SceneKind.NATURE, null, 60f, 60f, 20f, 50f, Position(0f, 0f, 0f), listOf(frog, robin), emptyList())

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

    /** What is silenced goes to the engine by id when the mix changes, once; the engine keeps it through undo and rebuilds. */
    @Test
    fun theMixSilencesSoundsByIdAndSendsNothingTwice() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        session.mix(LayerMix().toggleMute("frog"))
        session.mix(LayerMix().toggleMute("frog"))
        assertEquals(listOf<Pair<Command, String?>>(Command.SoundMute("frog", true) to null), engine.calls)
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
