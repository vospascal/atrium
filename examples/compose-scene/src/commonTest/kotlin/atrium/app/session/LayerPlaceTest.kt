package atrium.app.session

import atrium.engine.Bout
import atrium.engine.Command
import atrium.engine.EmitterKind
import atrium.engine.EngineException
import atrium.engine.Position
import atrium.engine.SceneDescription
import atrium.engine.SceneKind
import atrium.engine.SoundLayer
import atrium.engine.SourceDescription
import atrium.engine.Take
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * What [Session] asks of the engine when a layer is placed apart, moved, taken back and coloured,
 * and how it groups a drag, with an engine that only records the commands and the gestures they
 * carry. What the engine does with them (the step it keeps, its name) is the engine's own tests'.
 */
class LayerPlaceTest {
    private val pings = SoundLayer("pings", "pings", 0f, false, false, null, "#ffc107", false)
    private val calm = SourceDescription(
        "calm", 2u, 360f, -60f, "Calm 2", null, "#ff6b35", Position(0f, 0f, 0f), 65f, 1f, EmitterKind.OBJECT, null, 0f, 360f,
        Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), listOf(pings), true, false,
    )
    private val described = SceneDescription(SceneKind.NATURE, null, 60f, 60f, 20f, 50f, Position(0f, 0f, 0f), listOf(calm), emptyList(), emptyList())

    private fun session(engine: RecordingEngine) = Session(Memory()).apply {
        this.engine = engine
        description = engine.scene()
    }

    private fun place(at: Position?) = Command.LayerPlace("calm", "pings", at)

    /** Placing a layer is one command and no gesture, and its sound's description shows it placed at once, so the map can draw it. */
    @Test
    fun placingALayerIsACommandAndShowsAtOnce() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        session.placeLayer(calm, pings, Position(1f, 0f, 0f))
        assertEquals(listOf<Pair<Command, String?>>(place(Position(1f, 0f, 0f)) to null), engine.calls)
        assertEquals(Position(1f, 0f, 0f), session.description!!.sources.single().layers.single().offset)
        assertTrue(session.unsaved, "the engine says the scene was changed")
        assertEquals(listOf("step 1"), session.history!!.undoable, "and its steps are the engine's, by name")
        assertNull(session.layerFailure)
    }

    /**
     * A drag sends every point under one gesture name and is one step; a second drag has another
     * name and is another; taking the layer back after is a plain command, a step of its own.
     */
    @Test
    fun aDragIsOneGestureTwoDragsAreTwoAndTakingItBackNone() {
        val placed = pings.copy(offset = Position(1f, 0f, 0f))
        val engine = RecordingEngine(described)
        val session = session(engine)
        session.gestures.begin()
        repeat(3) { step -> session.placeLayer(calm, placed, Position(1f + step, 0f, .5f)) }
        session.gestures.end()
        session.gestures.begin()
        session.placeLayer(calm, placed, Position(5f, 0f, .5f))
        session.gestures.end()
        session.placeLayer(calm, placed, null)
        val gestures = engine.calls.map { it.second }
        assertTrue(gestures.take(4).all { it != null })
        assertEquals(1, gestures.take(3).toSet().size, "one drag, one gesture")
        assertNotEquals(gestures[2], gestures[3], "a second drag of the same layer is another gesture")
        assertNull(gestures[4], "taking it back is a step of its own")
        assertEquals(place(null), engine.calls.last().first)
    }

    /** Taking back a layer that has no place asks nothing of the engine. */
    @Test
    fun aLayerWithNoPlaceIsNotTakenBack() {
        val engine = RecordingEngine(described)
        session(engine).placeLayer(calm, pings, null)
        assertEquals(emptyList(), engine.calls)
    }

    /** The engine's refusals are said in plain words, and nothing changes. */
    @Test
    fun aRefusalIsSaidInPlainWords() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        engine.refusal = EngineException.NoFreeLayerVoice("the scene's 16 placed layers are all in use")
        session.placeLayer(calm, pings, Position(1f, 0f, 0f))
        assertEquals("Every one of the scene's layer voices is in use: take a placed layer back to its sound first.", session.layerFailure)
        assertNull(session.description!!.sources.single().layers.single().offset)
        engine.refusal = EngineException.Refused("the layers of River cannot be placed apart yet")
        session.placeLayer(calm.copy(name = "River", layersSeparable = false), pings, Position(1f, 0f, 0f))
        assertEquals("The layers of River cannot be placed apart yet.", session.layerFailure)
        engine.refusal = null
        session.placeLayer(calm, pings, Position(1f, 0f, 0f))
        assertNull(session.layerFailure, "the next placing that works clears it")
    }

    /** A colour is a plain command, and null asks for its default colour again. */
    @Test
    fun colouringALayerIsACommandEach() {
        val engine = RecordingEngine(described)
        val session = session(engine)
        session.colorLayer(calm, pings, "#4fc3f7")
        session.colorLayer(calm, pings, null)
        assertEquals(
            listOf<Pair<Command, String?>>(Command.LayerColor("calm", "pings", "#4fc3f7") to null, Command.LayerColor("calm", "pings", null) to null),
            engine.calls,
            "two swatches clicked one after the other are two steps of the engine's, not one gesture",
        )
    }
}
