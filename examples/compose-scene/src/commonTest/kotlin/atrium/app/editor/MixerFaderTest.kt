package atrium.app.editor

import atrium.app.session.Gestures
import atrium.app.session.Memory
import atrium.app.session.RecordingEngine
import atrium.app.session.Session
import atrium.engine.Bout
import atrium.engine.Command
import atrium.engine.EmitterKind
import atrium.engine.Position
import atrium.engine.SceneDescription
import atrium.engine.SceneKind
import atrium.engine.SourceDescription
import atrium.engine.Take
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** What a mixer fader sets for a drag or a key, and how the mixer's other controls reach the engine. */
class MixerFaderTest {
    private val range = LoudestLayerLevel - QuietestLayerLevel

    @Test
    fun theWholeTravelIsTheWholeRangeAndUpIsLouder() {
        assertEquals(QuietestLayerLevel + range / 2, draggedLevel(QuietestLayerLevel, -50f, 100f, fine = false), "half the travel up from the bottom is half the range")
        assertEquals(LoudestLayerLevel, draggedLevel(LoudestLayerLevel, -10f, 100f, fine = false), "stops at the top")
        assertEquals(QuietestLayerLevel, draggedLevel(QuietestLayerLevel, 10f, 100f, fine = false), "stops at the bottom")
        assertTrue(draggedLevel(60f, -5f, 100f, fine = false) > 60f)
        assertTrue(draggedLevel(60f, 5f, 100f, fine = false) < 60f)
        assertEquals(60f, draggedLevel(60f, 5f, 0f, fine = false), "a fader with no travel does not move")
    }

    /** ⌘ or Ctrl moves it a tenth as far for the same drag. */
    @Test
    fun aFineDragMovesATenthAsFar() {
        val coarse = draggedLevel(60f, -20f, 100f, fine = false) - 60f
        val fine = draggedLevel(60f, -20f, 100f, fine = true) - 60f
        assertTrue(abs(fine - coarse * FaderFineFactor) < .06f, "$fine against $coarse")
    }

    /**
     * A drag is measured from the press: three hundred steps of a third of a pixel on a 300 px travel
     * are as far as one move of 100 px. Added up step by step, each rounded to a twentieth of a dB, the
     * same steps came to 30 dB instead of 26.65 (each 0.089 dB rounded to 0.1): the cap ran ahead of
     * the pointer.
     */
    @Test
    fun theCapStaysUnderThePointer() {
        val drag = FaderDrag(40f, pressedAt = 200f, travel = 300f, fine = false)
        var level = 40f
        var y = 200f
        repeat(300) {
            y -= 1f / 3f
            level = drag.levelAt(y, fine = false)
        }
        assertEquals(draggedLevel(40f, -100f, 300f, fine = false), level)
        var stepped = 40f
        repeat(300) { stepped = draggedLevel(stepped, -1f / 3f, 300f, fine = false) }
        assertTrue(abs(stepped - level) > 3f, "the old way, step by step, drifts: $stepped against $level")
        // No level written into the scene is longer than a twentieth of a dB.
        assertEquals(level, kotlin.math.round(level * 20f) / 20f)
    }

    /** The first level of a drag counts the distance moved before the drag began (the touch slop). */
    @Test
    fun theSlopIsNotLost() {
        val drag = FaderDrag(60f, pressedAt = 100f, travel = 80f, fine = false)
        assertEquals(draggedLevel(60f, -9f, 80f, fine = false), drag.levelAt(91f, fine = false))
    }

    /** ⌘ pressed mid-drag goes on from where the fader is, a tenth as fast; let go, full speed again. */
    @Test
    fun aFineDragGoesOnFromWhereTheFaderIs() {
        val drag = FaderDrag(50f, pressedAt = 100f, travel = 100f, fine = false)
        assertEquals(60f, drag.levelAt(87.5f, fine = false))
        assertEquals(60f, drag.levelAt(87.5f, fine = true), "pressing ⌘ moves nothing")
        assertEquals(61f, drag.levelAt(75f, fine = true))
        assertEquals(61f, drag.levelAt(75f, fine = false), "letting it go moves nothing")
        assertEquals(71f, drag.levelAt(62.5f, fine = false))
    }

    /** Pushed past the top, the cap waits there until the pointer is back on it. */
    @Test
    fun pastAnEndTheCapWaitsForThePointer() {
        val drag = FaderDrag(90f, pressedAt = 100f, travel = 80f, fine = false)
        assertEquals(LoudestLayerLevel, drag.levelAt(40f, fine = false))
        assertEquals(LoudestLayerLevel, drag.levelAt(85f, fine = false), "5 dB past the top is 5 px above the cap")
        assertEquals(LoudestLayerLevel - 5f, drag.levelAt(95f, fine = false))
    }

    @Test
    fun anArrowKeyMovesHalfADecibelAndShiftTenTimesThat() {
        assertEquals(65.5f, steppedLevel(65f, 1))
        assertEquals(64.5f, steppedLevel(65f, -1))
        assertEquals(70f, steppedLevel(65f, 10))
        assertEquals(LoudestLayerLevel, steppedLevel(99.8f, 10))
        assertEquals(QuietestLayerLevel, steppedLevel(20.2f, -1))
    }

    @Test
    fun theCapStandsWhereTheLevelIs() {
        assertEquals(0f, faderPosition(QuietestLayerLevel))
        assertEquals(1f, faderPosition(LoudestLayerLevel))
        assertEquals(.5f, faderPosition((QuietestLayerLevel + LoudestLayerLevel) / 2))
        assertEquals(1f, faderPosition(140f))
    }

    private fun sound(id: String, slot: UShort, group: String? = null, kind: EmitterKind = EmitterKind.OBJECT) = SourceDescription(
        id, slot, 360f, -60f, id.replaceFirstChar { it.uppercase() }, group, "#ff6b35", Position(0f, 0f, 0f), 65f, 1f, kind, null,
        0f, 360f, Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), emptyList(), false, false,
    )

    /** The strips follow the Layers panel: its folders in turn, and in each folder its sounds, not the scene file's order. */
    @Test
    fun stripsAreInTheOrderOfTheLayersPanel() {
        val sounds = listOf(sound("rain", 0u, "Weather"), sound("frog", 1u, "Creatures"), sound("wind", 2u, "Weather"), sound("tone", 3u), sound("robin", 4u, "Creatures/Birds"))
        assertEquals(listOf("rain", "wind", "frog", "robin", "tone"), inLayersOrder(sounds).map { it.id })
    }

    @Test
    fun aFieldIsAmbientAndEverythingElseAPoint() {
        assertEquals("Ambient", kindLabel(sound("wind", 0u, kind = EmitterKind.FIELD)))
        assertEquals("Point", kindLabel(sound("frog", 0u)))
    }

    private val frog = sound("frog", 0u)
    private val robin = sound("robin", 1u)
    private val rain = sound("rain", 2u)

    private fun session(engine: RecordingEngine) = Session(Memory()).apply {
        this.engine = engine
        description = engine.scene()
    }

    private fun engine() = RecordingEngine(SceneDescription(SceneKind.NATURE, null, 60f, 60f, 20f, 50f, Position(0f, 0f, 0f), listOf(frog, robin, rain), emptyList(), emptyList()))

    /**
     * What a fader's drag does to the session, as the fader makes it: the gesture opens at the first movement and
     * closes at the release, every level of the drag carries its name, and the next drag has another.
     */
    @Test
    fun aFaderDragIsOneGestureAndTheNextDragAnother() {
        val engine = engine()
        val session = session(engine)
        val gestures: Gestures = session.gestures
        fun drag(from: Float, moves: List<Float>) {
            gestures.begin()
            var level = from
            for (movedDown in moves) {
                level = draggedLevel(level, movedDown, 100f, fine = false)
                session.level("frog", level)
            }
            gestures.end()
        }
        drag(65f, List(12) { -2f })
        drag(80f, List(6) { 3f })
        val levels = engine.calls.filter { it.first is Command.SoundLevel }
        assertEquals(18, levels.size)
        val first = levels.take(12).map { it.second }.toSet()
        val second = levels.drop(12).map { it.second }.toSet()
        assertEquals(1, first.size, "one drag, one gesture")
        assertEquals(1, second.size)
        assertNotNull(first.single())
        assertNotEquals(first, second, "two drags, two steps")
        assertTrue(levels.take(12).map { (it.first as Command.SoundLevel).levelDb }.zipWithNext().all { (before, after) -> after > before }, "up is louder")
    }

    /** Mute is the engine's: one command a press, in the sound's own id; pressed again it lets the sound sound. */
    @Test
    fun muteSendsTheEnginesMuteAndPressedAgainLiftsIt() {
        val engine = engine()
        val session = session(engine)
        session.toggleMute(listOf(frog))
        session.toggleMute(listOf(session.description!!.sources.first { it.id == "frog" }))
        assertEquals(listOf(Command.SoundMute("frog", true), Command.SoundMute("frog", false)), engine.calls.map { it.first })
    }

    /**
     * Solo is the S key's hearing alone: the others are muted through the engine and the soloed sound sounds; a second solo
     * joins the first; taking each off gives back what was muted before, a sound muted by hand staying muted.
     */
    @Test
    fun soloIsHearingAloneAndGivesBackWhatWasMutedBefore() {
        val engine = engine()
        val session = session(engine)
        session.toggleMute(listOf(rain))
        engine.calls.clear()
        session.toggleSolo("frog")
        assertEquals(setOf("frog"), session.heardAlone)
        assertEquals(setOf("robin"), engine.calls.map { it.first }.filterIsInstance<Command.SoundMute>().filter { it.muted }.map { it.sound }.toSet(), "robin is muted; rain already was")
        session.toggleSolo("robin")
        assertEquals(setOf("frog", "robin"), session.heardAlone)
        assertTrue(session.description!!.sources.first { it.id == "robin" }.muted.not(), "robin sounds with frog")
        session.toggleSolo("frog")
        session.toggleSolo("robin")
        assertEquals(emptySet(), session.heardAlone)
        val after = session.description!!.sources.associate { it.id to it.muted }
        assertEquals(mapOf("frog" to false, "robin" to false, "rain" to true), after, "only what was muted by hand is still muted")
    }
}
