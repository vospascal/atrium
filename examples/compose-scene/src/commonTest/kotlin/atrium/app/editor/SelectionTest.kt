package atrium.app.editor

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class SelectionTest {
    private fun of(vararg ids: String) = Selection(ids.toSet())

    @Test
    fun aPlainClickSelectsOneThingAndEmptyGroundNothing() {
        assertEquals(of("frog"), of("robin", "wind").clicked("frog", adding = false))
        assertEquals(Selection(), of("robin", "wind").clicked(null, adding = false))
    }

    @Test
    fun aClickWithShiftAddsASoundAndTakesItOutAgain() {
        val two = of("robin").clicked("frog", adding = true)
        assertEquals(of("robin", "frog"), two)
        assertEquals(of("robin"), two.clicked("frog", adding = true))
        assertEquals(two, two.clicked(null, adding = true), "a miss with Shift held keeps what was selected")
    }

    /** The listener is moved by itself, so it never joins a group of sounds, nor they it. */
    @Test
    fun theListenerIsOnlyEverSelectedAlone() {
        assertEquals(of(ListenerId), of("robin", "frog").clicked(ListenerId, adding = true))
        assertEquals(of("robin"), of(ListenerId).clicked("robin", adding = true))
    }

    @Test
    fun inAListAClickOnTheOnlySelectedRowLetsGo() {
        assertEquals(Selection(), of("robin").clickedInList("robin", adding = false))
        assertEquals(of("robin"), of("robin", "frog").clickedInList("robin", adding = false))
    }

    /** Dragging one of several selected sounds carries them all; dragging another carries only that one. */
    @Test
    fun aDragCarriesTheSelectionItStartsIn() {
        assertEquals(of("robin", "frog"), of("robin", "frog").grabbed("frog"))
        assertEquals(of("wind"), of("robin", "frog").grabbed("wind"))
    }

    @Test
    fun soundsTakenOutOfTheSceneAreForgotten() {
        assertEquals(of("robin"), of("robin", "frog").among(listOf("robin", "wind")))
        assertEquals(of(ListenerId), of(ListenerId).among(emptyList()))
    }

    /** Sounds keep the order they were picked in, through adding, taking out and forgetting. */
    @Test
    fun theOrderOfPickingIsKept() {
        val three = Selection().clicked("wind", adding = true).clicked("robin", adding = true).clicked("frog", adding = true)
        assertEquals(listOf("wind", "robin", "frog"), three.ids.toList())
        assertEquals(listOf("wind", "frog"), three.clicked("robin", adding = true).ids.toList())
        assertEquals(listOf("robin", "frog"), three.among(listOf("frog", "robin")).ids.toList())
    }

    @Test
    fun onlyOneThingSelectedIsSingle() {
        assertEquals("robin", of("robin").single)
        assertEquals(null, of("robin", "frog").single)
        assertEquals(null, Selection().single)
    }

    private val pings = layerId("calm", "pings")

    @Test
    fun aLayerIdNamesItsSoundAndKeyAndIsNeverASoundsId() {
        assertEquals(LayerKey("calm", "pings"), layerKeyOf(pings))
        assertEquals(LayerKey("calm-2", "octave-1"), layerKeyOf(layerId("calm-2", "octave-1")))
        assertEquals(null, layerKeyOf("calm"))
        assertEquals(null, layerKeyOf(ListenerId))
    }

    /** A plain click on a layer selects it alone; a click on its sound then selects the sound. */
    @Test
    fun aClickOnALayerSelectsItAloneAndOnItsSoundTheSound() {
        val layer = of("robin", "wind").clicked(pings, adding = false)
        assertEquals(of(pings), layer)
        assertEquals(LayerKey("calm", "pings"), layer.layer)
        assertEquals(of("calm"), layer.clicked("calm", adding = false))
        assertEquals(null, of("calm").layer)
    }

    /** Shift or ⌘ do not gather layers: a layer is placed and coloured by itself, as the listener is moved by itself. */
    @Test
    fun withShiftALayerIsStillSelectedAlone() {
        assertEquals(of(pings), of("robin", "frog").clicked(pings, adding = true))
        assertEquals(of("robin"), of(pings).clicked("robin", adding = true))
        assertEquals(of(layerId("calm", "swoosh")), of(pings).clicked(layerId("calm", "swoosh"), adding = true))
        assertEquals(of("robin", "frog"), of(pings).clickedFolder(listOf("robin", "frog"), adding = true), "a folder added to a layer lets go of the layer")
        assertEquals(Selection(), of(pings).clickedInList(pings, adding = false), "a click on the only selected row lets go")
    }

    /** A layer selected draws its sound as selected; a sound's layers stay in the selection while their sound is in the scene. */
    @Test
    fun aSelectedLayerHighlightsItsSoundAndGoesWithIt() {
        assertTrue(of(pings).highlights("calm"))
        assertFalse(of(pings).highlights("robin"))
        assertTrue(of("calm").highlights("calm"))
        assertEquals(of(pings), of(pings).among(listOf("calm", "robin")))
        assertEquals(Selection(), of(pings).among(listOf("robin")))
        assertEquals(of(pings), of(pings).grabbed(pings))
    }
}
