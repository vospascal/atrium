package atrium.app.editor

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import atrium.app.Point
import atrium.app.ink.parseColor
import atrium.engine.Bout
import atrium.engine.EmitterKind
import atrium.engine.Position
import atrium.engine.SoundLayer
import atrium.engine.SourceDescription
import atrium.engine.Take
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Placed layers on the editor's map: where they are drawn, in what colour, how a drag moves one, and where Place apart puts one. */
class LayerMarkersTest {
    private val foreground = Color.Black

    private fun layer(key: String, offset: Position? = null, mute: Boolean = false, solo: Boolean = false, color: String = "#4fc3f7") =
        SoundLayer(key, key, 0f, solo, mute, offset, color, false)

    private fun sound(id: String, slot: Int, layers: List<SoundLayer>) = SourceDescription(
        id, slot.toUShort(), 360f, -60f, id, null, "#ff6b35", Position(0f, 0f, 0f), 65f, 1f, EmitterKind.OBJECT, null, 0f, 360f,
        Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), layers, true, false,
    )

    private fun marker(slot: Int, id: String, at: Point, height: Float = 1.5f, silent: Boolean = false) = Marker(
        slot.toUShort(), id, id, at, height, foreground, reach = 5f, ambient = false, beamHalfAngle = null, facing = 0f,
        size = 0f, arc = 360f, strength = .5f, silent = silent, sounding = true,
    )

    private val calm = sound(
        "calm", 3,
        listOf(
            layer("chords"),
            layer("pings", Position(-2f, 3f, 0f), color = "#ffc107"),
            layer("swoosh", Position(2f, -2f, 1.5f), color = "#ce93d8"),
        ),
    )

    private fun close(expected: Float, actual: Float) = assertTrue(abs(expected - actual) < 1e-4f, "expected $expected, got $actual")

    /** Only placed layers have a marker, each at its sound's marker plus its offset, its height its sound's and its own. */
    @Test
    fun aPlacedLayerIsDrawnAtItsSoundPlusItsOffset() {
        val markers = layerMarkers(listOf(calm), listOf(marker(3, "calm", Point(10f, 4f))), null, Selection(), foreground, null)
        assertEquals(listOf("pings", "swoosh"), markers.map { it.key })
        assertEquals(Point(8f, 7f), markers[0].offset)
        assertEquals(Point(10f, 4f), markers[0].anchor)
        close(1.5f, markers[0].height)
        assertEquals(Point(12f, 2f), markers[1].offset)
        close(3f, markers[1].height)
        assertEquals(layerId("calm", "pings"), markers[0].id)
    }

    /** The markers are drawn from where the sound's marker is now, so they follow a sound that is dragged or travels. */
    @Test
    fun aPlacedLayerFollowsItsSoundWhenItMoves() {
        val before = layerMarkers(listOf(calm), listOf(marker(3, "calm", Point(10f, 4f))), null, Selection(), foreground, null)
        val after = layerMarkers(listOf(calm), listOf(marker(3, "calm", Point(-5f, 1f))), null, Selection(), foreground, null)
        assertEquals(Point(-7f, 4f), after[0].offset)
        assertEquals(before[0].offset.x - 15f, after[0].offset.x)
    }

    /** While a layer is dragged its offset is the map's own, not yet the description's. */
    @Test
    fun aHeldLayerIsDrawnWhereTheDragHasIt() {
        val held = HeldLayer(3u, "pings", Position(1f, 1f, 0f))
        val markers = layerMarkers(listOf(calm), listOf(marker(3, "calm", Point(10f, 4f))), held, Selection(), foreground, null)
        assertEquals(Point(11f, 5f), markers.first { it.key == "pings" }.offset)
        assertEquals(Point(12f, 2f), markers.first { it.key == "swoosh" }.offset, "the other layer stays where it is")
    }

    /** Black and white unless the layer or its sound is selected; then its own colour, or the one tint of the Monochrome look. */
    @Test
    fun aLayerIsInItsOwnColourOnlyWhenItOrItsSoundIsSelected() {
        val sounds = listOf(calm)
        val markers = listOf(marker(3, "calm", Point(0f, 0f)))
        fun colours(selection: Selection, tint: Color? = null) = layerMarkers(sounds, markers, null, selection, foreground, tint).map { it.color }
        assertEquals(listOf(foreground, foreground), colours(Selection()))
        assertEquals(listOf(parseColor("#ffc107"), parseColor("#ce93d8")), colours(Selection(setOf("calm"))))
        assertEquals(listOf(parseColor("#ffc107"), foreground), colours(Selection(setOf(layerId("calm", "pings")))))
        assertEquals(listOf(Color.White, Color.White), colours(Selection(setOf("calm")), tint = Color.White))
    }

    /** A layer that is muted, left out by another's solo, or whose sound is silenced, is drawn as not heard. */
    @Test
    fun aLayerNotHeardIsSilent() {
        val muted = sound("calm", 3, listOf(layer("pings", Position(1f, 0f, 0f), mute = true), layer("swoosh", Position(0f, 1f, 0f))))
        val soloed = sound("calm", 3, listOf(layer("pings", Position(1f, 0f, 0f)), layer("swoosh", Position(0f, 1f, 0f), solo = true)))
        val at = listOf(marker(3, "calm", Point(0f, 0f)))
        assertEquals(listOf(true, false), layerMarkers(listOf(muted), at, null, Selection(), foreground, null).map { it.silent })
        assertEquals(listOf(true, false), layerMarkers(listOf(soloed), at, null, Selection(), foreground, null).map { it.silent })
        val silenced = listOf(marker(3, "calm", Point(0f, 0f), silent = true))
        assertEquals(listOf(true, true), layerMarkers(listOf(soloed), silenced, null, Selection(), foreground, null).map { it.silent })
    }

    /** A drag puts the layer under the pointer: the pointer less its sound's live place, keeping the layer's height. */
    @Test
    fun aDragGivesThePointerLessTheSoundAndKeepsTheHeight() {
        assertEquals(Position(-3f, 2.5f, 1.5f), layerOffsetFor(Point(7f, 6.5f), Point(10f, 4f), 1.5f))
    }

    /** Place apart takes the first of east, north, west and south, a metre out, that no placed layer of the sound stands near. */
    @Test
    fun placeApartTakesAFreeSideAMetreOut() {
        assertEquals(Position(1f, 0f, 0f), firstPlaceApart(listOf(layer("chords"), layer("pings"))))
        assertEquals(Position(0f, 1f, 0f), firstPlaceApart(listOf(layer("pings", Position(1.2f, .1f, 0f)), layer("chords"))))
        val allTaken = listOf(Position(1f, 0f, 0f), Position(0f, 1f, 0f), Position(-1f, 0f, 0f), Position(0f, -1f, 0f)).mapIndexed { index, at -> layer("l$index", at) }
        assertEquals(Position(1f, 0f, 0f), firstPlaceApart(allTaken), "east when every side is taken")
    }

    /** A placed layer is picked before the sound it stands near, but only close to its dot; the listener still comes first. */
    @Test
    fun aPlacedLayerIsPickedBeforeItsSound() {
        val view = TopDown(Size(800f, 600f), reach = 30f)
        val sounds = listOf(marker(3, "calm", Point(10f, 0f)))
        val layers = layerMarkers(listOf(sound("calm", 3, listOf(layer("pings", Position(2f, 0f, 0f))))), sounds, null, Selection(), foreground, null)
        val onLayer = view.toScreen(Point(12f, 0f))
        val onSound = view.toScreen(Point(10f, 0f))
        assertEquals(layerId("calm", "pings"), clickedAt(view, onLayer, 1f, sounds, layers, Point(0f, 0f)))
        assertEquals("calm", clickedAt(view, onSound, 1f, sounds, layers, Point(0f, 0f)))
        assertEquals("calm", clickedAt(view, onLayer + Offset(-14f, 0f), 1f, sounds, layers, Point(0f, 0f)), "past a layer's reach the sound is picked")
        assertIs<Grab.Layer>(grabAt(view, onLayer, 1f, sounds, layers, Selection(), Point(0f, 0f), 0f))
        assertIs<Grab.Sound>(grabAt(view, onSound, 1f, sounds, layers, Selection(), Point(0f, 0f), 0f))
        assertNull(pickLayer(layers, view, view.toScreen(Point(0f, 0f)), 1f))
    }

    /**
     * A layer straight above its sound would hide the sound's dot on a map from above: it is drawn
     * just above the dot (just below for one beneath), where it can be picked, and the sound is
     * still picked on its own dot. A layer two metres away is drawn where it is.
     */
    @Test
    fun aLayerOnItsSoundIsDrawnJustAboveOrBelowIt() {
        val view = TopDown(Size(800f, 600f), reach = 30f)
        val sounds = listOf(marker(3, "calm", Point(10f, 0f)))
        val stacked = sound("calm", 3, listOf(layer("colour", Position(0f, 0f, 1.5f)), layer("rumble", Position(.1f, 0f, -1f)), layer("pings", Position(2f, 0f, 0f))))
        val (colour, rumble, pings) = layerMarkers(listOf(stacked), sounds, null, Selection(), foreground, null)
        val dot = view.toScreen(Point(10f, 0f))
        assertEquals(Offset(dot.x, dot.y - 22f), layerOnScreen(colour, view, 1f))
        assertEquals(Offset(dot.x, dot.y + 22f), layerOnScreen(rumble, view, 1f))
        assertEquals(view.toScreen(Point(12f, 0f)), layerOnScreen(pings, view, 1f))
        assertEquals(layerId("calm", "colour"), clickedAt(view, Offset(dot.x, dot.y - 22f), 1f, sounds, listOf(colour, rumble, pings), Point(0f, 0f)))
        assertEquals("calm", clickedAt(view, dot, 1f, sounds, listOf(colour, rumble, pings), Point(0f, 0f)))
    }
}
