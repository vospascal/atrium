package atrium.app.session

import atrium.app.SettingsStore
import atrium.engine.Bout
import atrium.engine.EditHistory
import atrium.engine.EmitterKind
import atrium.engine.Engine
import atrium.engine.EngineException
import atrium.engine.NoHandle
import atrium.engine.Position
import atrium.engine.SceneDescription
import atrium.engine.SceneKind
import atrium.engine.SoundLayer
import atrium.engine.SourceDescription
import atrium.engine.Take
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * What [Session] asks of the engine when a layer is placed apart, moved, taken back and coloured,
 * and how it names the steps, with an engine that only records the calls.
 */
class LayerPlaceTest {
    private class Memory : SettingsStore {
        override fun read(key: String): String? = null
        override fun write(key: String, value: String) {}
    }

    /** Records the calls; [refusal] is thrown by the next place, as the engine would. */
    private class Recording(var scene: SceneDescription) : Engine(NoHandle) {
        val calls = mutableListOf<String>()
        val remembered = mutableListOf<String>()
        var refusal: EngineException? = null

        override fun remember(label: String) {
            remembered += label
        }

        override fun history() = EditHistory(remembered.toList(), emptyList())

        override fun scene() = scene

        override fun setSourceLayerPlace(slot: UShort, key: String, offset: Position?) {
            refusal?.let { throw it }
            calls += "place $slot $key ${offset?.let { "${it.x},${it.y},${it.z}" }}"
            scene = scene.copy(sources = scene.sources.map { sound -> sound.copy(layers = sound.layers.map { if (it.key == key) it.copy(offset = offset) else it }) })
        }

        override fun setSourceLayerColor(slot: UShort, key: String, color: String?) {
            calls += "color $slot $key $color"
        }
    }

    private val pings = SoundLayer("pings", "pings", 0f, false, false, null, "#ffc107", false)
    private val calm = SourceDescription(
        "calm", 2u, 360f, -60f, "Calm 2", null, "#ff6b35", Position(0f, 0f, 0f), 65f, 1f, EmitterKind.OBJECT, null, 0f, 360f,
        Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), listOf(pings), true,
    )
    private val described = SceneDescription(SceneKind.NATURE, null, 60f, 60f, 20f, 50f, Position(0f, 0f, 0f), listOf(calm), emptyList())

    private fun session(engine: Recording) = Session(Memory()).apply {
        this.engine = engine
        description = engine.scene()
    }

    /** Placing a layer is one step, and its sound's description shows it placed at once, so the map can draw it. */
    @Test
    fun placingALayerIsAStepAndShowsAtOnce() {
        val engine = Recording(described)
        val session = session(engine)
        session.placeLayer(calm, pings, Position(1f, 0f, 0f))
        assertEquals(listOf("place 2 pings 1.0,0.0,0.0"), engine.calls)
        assertEquals(listOf("Place layer · pings"), engine.remembered)
        assertEquals(Position(1f, 0f, 0f), session.description!!.sources.single().layers.single().offset)
        assertTrue(session.unsaved)
        assertNull(session.layerFailure)
    }

    /** A drag sends every point and is one step; taking the layer back after is a step of its own. */
    @Test
    fun aDragIsOneStepAndTakingItBackAnother() {
        val placed = pings.copy(offset = Position(1f, 0f, 0f))
        val engine = Recording(described)
        val session = session(engine)
        repeat(3) { step -> session.placeLayer(calm, placed, Position(1f + step, 0f, .5f)) }
        session.placeLayer(calm, placed, null)
        assertEquals(listOf("place 2 pings 1.0,0.0,0.5", "place 2 pings 2.0,0.0,0.5", "place 2 pings 3.0,0.0,0.5", "place 2 pings null"), engine.calls)
        assertEquals(listOf("Move layer · pings", "Layer back to its sound · pings"), engine.remembered)
    }

    /** Taking back a layer that has no place asks nothing of the engine. */
    @Test
    fun aLayerWithNoPlaceIsNotTakenBack() {
        val engine = Recording(described)
        session(engine).placeLayer(calm, pings, null)
        assertEquals(emptyList(), engine.calls)
        assertEquals(emptyList(), engine.remembered)
    }

    /** The engine's refusals are said in plain words, and nothing changes. */
    @Test
    fun aRefusalIsSaidInPlainWords() {
        val engine = Recording(described)
        val session = session(engine)
        engine.refusal = EngineException.NoFreeLayerVoice("the scene's 16 placed layers are all in use")
        session.placeLayer(calm, pings, Position(1f, 0f, 0f))
        assertEquals("Every one of the scene's layer voices is in use: take a placed layer back to its sound first.", session.layerFailure)
        assertNull(session.description!!.sources.single().layers.single().offset)
        engine.refusal = EngineException.Scene("scene could not be built: the layers of River cannot be placed apart yet")
        session.placeLayer(calm.copy(name = "River", layersSeparable = false), pings, Position(1f, 0f, 0f))
        assertEquals("The layers of River cannot be placed apart yet.", session.layerFailure)
        engine.refusal = null
        session.placeLayer(calm, pings, Position(1f, 0f, 0f))
        assertNull(session.layerFailure, "the next placing that works clears it")
    }

    /** A colour is a step, and null asks for its default colour again. */
    @Test
    fun colouringALayerIsAStep() {
        val engine = Recording(described)
        val session = session(engine)
        session.colorLayer(calm, pings, "#4fc3f7")
        session.colorLayer(calm, pings, null)
        assertEquals(listOf("color 2 pings #4fc3f7", "color 2 pings null"), engine.calls)
        assertEquals(listOf("Colour layer · pings"), engine.remembered, "two swatches clicked one after the other are one step")
    }
}
