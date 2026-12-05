package atrium.app.player

import androidx.compose.ui.graphics.Color
import atrium.app.Point
import atrium.app.ink.LayerInk
import atrium.app.ink.Plume
import atrium.app.ink.SoundInk
import kotlin.test.Test
import kotlin.test.assertEquals

/** What the player's 3D map draws for a sound drawn as one plume and for one drawn layer by layer. */
class ScenePinsTest {
    private val robin = SoundInk("Robin", Point(3f, 4f), Plume(0f, .6f, Color.Green))
    private val calm = SoundInk(
        "Calm 2", Point(-2f, 5f, 1f), Plume(0f, .8f, Color.Red),
        listOf(
            LayerInk("chords", Point(-2f, 5f, 1f), placed = false, Plume(0f, .5f, Color.Red)),
            LayerInk("pings", Point(-6f, 9f, 1f), placed = true, Plume(0f, .9f, Color.Yellow)),
        ),
    )

    @Test
    fun aSoundOfOneStreamIsOnePin() {
        assertEquals(listOf(Pin("Robin", Point(3f, 4f), robin.plume)), pinsFor(listOf(robin), null))
    }

    /** A layered sound keeps its pin; an unplaced layer is a halo at it, a placed one a small pin joined to it. */
    @Test
    fun aLayeredSoundHasAHaloOrAPinForEachLayer() {
        val pins = pinsFor(listOf(calm), null)
        assertEquals(listOf(PinKind.Layered, PinKind.LayerHalo, PinKind.PlacedLayer), pins.map { it.kind })
        assertEquals(Point(-2f, 5f, 1f), pins[1].offset, "the halo gathers at its sound's pin")
        assertEquals(Color.Red, pins[1].plume.color)
        assertEquals(Point(-6f, 9f, 1f), pins[2].offset)
        assertEquals(Point(-2f, 5f, 1f), pins[2].joinedTo)
        assertEquals(.9f, pins[2].plume.strength)
    }

    /** The Monochrome look replaces every colour, the layers' too. */
    @Test
    fun monochromeTintsEveryPin() {
        assertEquals(setOf(Color.White), pinsFor(listOf(robin, calm), Color.White).map { it.plume.color }.toSet())
    }

    /** The map's nodes: every pin it draws by name (not a layer's halo), a placed layer with its sound's name, and the listener. */
    @Test
    fun theMapNamesWhatItDraws() {
        assertEquals(
            listOf("Robin" to Point(3f, 4f), "Calm 2" to Point(-2f, 5f, 1f), "pings of Calm 2" to Point(-6f, 9f, 1f), "Listener" to Point(0f, 0f, 0f)),
            pinNodes(pinsFor(listOf(robin, calm), null)),
        )
    }
}
