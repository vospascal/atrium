package atrium.app.editor

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerButton
import androidx.compose.ui.input.pointer.PointerButtons
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.unit.Density
import atrium.app.session.LayerMix
import atrium.app.ui.Appearance
import atrium.app.ui.Backdrop
import atrium.app.ui.PlayerTheme
import atrium.engine.Bout
import atrium.engine.EmitterKind
import atrium.engine.Position
import atrium.engine.SoundLayer
import atrium.engine.SourceDescription
import atrium.engine.Take
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The Layers panel drawn without a window: two top folders, one of them folded, a folder three
 * deep, a sound unfolded to its layers, a muted sound in no folder and an empty folder made in
 * the app. The pictures go to `build/screenshots`, to be looked at. The drag tests press, move
 * and let go over the drawn rows, found by their colour dots, and check what the panel asks for.
 */
class LayersPictureTest {
    private val screenshots = File("examples/compose-scene/build/screenshots").apply { mkdirs() }

    private fun sound(id: String, name: String, group: String?, color: String, layers: List<SoundLayer> = emptyList()) = SourceDescription(
        id, 0u, 360f, -60f, name, group, color, Position(0f, 0f, 0f), 65f, 1f, EmitterKind.OBJECT, null, 0f, 360f, Position(1f, 0f, 0f),
        listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), layers, layers.isNotEmpty(),
    )

    private val wind = sound("wind", "Soft wind", "Weather", "#ef5350")
    private val rain = sound(
        "rain", "Rain on leaves", "Weather/Rain", "#ffc107",
        listOf(SoundLayer("hiss", "hiss", 0f, false, false, null, "#ffca28", false), SoundLayer("drops", "drops", -6f, false, true, null, "#ffe69c", false)),
    )
    private val downpour = sound("downpour", "Downpour on the glass roof", "Weather/Rain/Heavy", "#4fc3f7")
    private val robin = sound("robin", "Robin", "Creatures/Birds", "#66bb6a")
    private val frog = sound("frog", "Frogs", "Creatures", "#ab47bc")
    private val drum = sound("drum", "Frame drum", null, "#ff8a65")
    private val sounds = listOf(wind, robin, rain, downpour, frog, drum)

    private fun state() = LayerTreeState().apply {
        toggleFolded("Creatures")
        toggleOpen("rain")
        make(listOf("New folder"))
        renaming = null
    }

    private class Asked {
        val selections = mutableListOf<Selection>()
        val regroups = mutableListOf<Pair<String, List<Pair<String, String?>>>>()
    }

    @Composable
    private fun Panel(state: LayerTreeState, selection: Selection, asked: Asked, appearance: Appearance = Appearance.Light, mix: LayerMix = LayerMix().toggleMute("drum")) {
        PlayerTheme(appearance) {
            Column(Modifier.fillMaxSize().background(Backdrop)) {
                LayerTreeList(
                    sounds,
                    strengths = listOf(.6f, .3f, .8f, .45f, .2f, 0f),
                    layerLevels = mapOf("rain" to listOf(.7f, .4f)),
                    mix = mix,
                    selection = selection,
                    state = state,
                    onSelection = { asked.selections += it },
                    onMix = {},
                    onLayerMute = { _, _ -> },
                    onRegroup = { label, changes -> asked.regroups += label to changes.map { (sound, group) -> sound.id to group } },
                    onTyping = {},
                )
            }
        }
    }

    @Test
    fun pictures() {
        val rainBranch = Selection(setOf("rain", "downpour"))
        for ((name, width, appearance) in listOf(
            Triple("layers-tree.png", 300, Appearance.Light),
            Triple("layers-tree-dark.png", 300, Appearance.Dark),
            Triple("layers-tree-narrow.png", 220, Appearance.Light),
        )) {
            val image = ImageComposeScene(width * 2, 520 * 2, Density(2f)) { Panel(state(), rainBranch, Asked(), appearance) }.closing { it.render() }
            save(image, name)
            assertTrue(rowOf(image, wind.color) > 0f, "the wind's row is drawn")
        }
    }

    /** A sound's row dragged onto a row three folders deep goes into that folder, as one step. */
    @Test
    fun aSoundDraggedOntoARowGoesIntoItsFolder() {
        val asked = Asked()
        ImageComposeScene(300 * 2, 520 * 2, Density(2f)) { Panel(state(), Selection(), asked) }.closing { scene ->
            val image = scene.render()
            drag(scene, from = Offset(300f, rowOf(image, wind.color)), to = Offset(300f, rowOf(image, downpour.color)))
        }
        assertEquals<List<Pair<String, List<Pair<String, String?>>>>>(listOf("Move to folder · Heavy" to listOf("wind" to "Weather/Rain/Heavy")), asked.regroups)
    }

    /** A folder's heading dragged onto a row of the sounds in no folder makes it a top folder, with what it holds. */
    @Test
    fun aFolderDraggedOntoOtherGoesToTheTop() {
        val asked = Asked()
        val state = state()
        // Nothing muted, so the drum's dot is drawn in its own colour and can be found.
        ImageComposeScene(300 * 2, 520 * 2, Density(2f)) { Panel(state, Selection(), asked, mix = LayerMix()) }.closing { scene ->
            val image = scene.render()
            // The Rain heading lies between the wind's row and the rain's, all three as tall.
            val heading = (rowOf(image, wind.color) + rowOf(image, rain.color)) / 2
            drag(scene, from = Offset(300f, heading), to = Offset(300f, rowOf(image, drum.color)))
        }
        assertEquals<List<Pair<String, List<Pair<String, String?>>>>>(listOf("Move folder · Rain" to listOf("rain" to "Rain", "downpour" to "Rain/Heavy")), asked.regroups)
    }

    /** A click on a folder's name selects its whole branch; a second click straight after starts renaming it. */
    @Test
    fun clickingAFolderSelectsItAndASecondClickRenamesIt() {
        val asked = Asked()
        val state = state()
        ImageComposeScene(300 * 2, 520 * 2, Density(2f)) { Panel(state, Selection(), asked) }.closing { scene ->
            val image = scene.render()
            val windRow = rowOf(image, wind.color)
            val heading = windRow - (rowOf(image, rain.color) - windRow) / 2
            click(scene, Offset(300f, heading))
            assertEquals(listOf(Selection(setOf("wind", "rain", "downpour"))), asked.selections)
            click(scene, Offset(300f, heading))
            assertEquals(listOf("Weather"), state.renaming)
            save(scene.render(3_000_000_000), "layers-tree-renaming.png")
        }
    }

    private var clock = 1_000_000_000L

    private fun click(scene: ImageComposeScene, at: Offset) {
        scene.sendPointerEvent(PointerEventType.Move, at)
        scene.sendPointerEvent(PointerEventType.Press, at, timeMillis = clock / 1_000_000, buttons = PointerButtons(isPrimaryPressed = true), button = PointerButton.Primary)
        scene.sendPointerEvent(PointerEventType.Release, at, timeMillis = clock / 1_000_000 + 40, buttons = PointerButtons(), button = PointerButton.Primary)
        clock += 100_000_000
        scene.render(clock)
    }

    private fun drag(scene: ImageComposeScene, from: Offset, to: Offset) {
        scene.sendPointerEvent(PointerEventType.Move, from)
        scene.sendPointerEvent(PointerEventType.Press, from, timeMillis = clock / 1_000_000, buttons = PointerButtons(isPrimaryPressed = true), button = PointerButton.Primary)
        // Small steps, as a hand moves a mouse: the drag starts where the pointer crosses the touch
        // slop and then adds what lies past it, so one long first step would land the drop too far.
        val steps = 80
        for (step in 1..steps) {
            clock += 8_000_000
            val at = from + (to - from) * (step / steps.toFloat())
            scene.sendPointerEvent(PointerEventType.Move, at, timeMillis = clock / 1_000_000, buttons = PointerButtons(isPrimaryPressed = true))
            scene.render(clock)
        }
        save(scene.render(clock), "layers-tree-dragging.png")
        scene.sendPointerEvent(PointerEventType.Release, to, timeMillis = clock / 1_000_000, buttons = PointerButtons(), button = PointerButton.Primary)
        clock += 16_000_000
        scene.render(clock)
    }

    /** The middle, top to bottom, of the pixels drawn exactly in [color]: a sound's dot, so its row. */
    private fun rowOf(image: Image, color: String): Float {
        val wanted = color.removePrefix("#").toInt(16)
        val bitmap = Bitmap.makeFromImage(image)
        val rows = mutableListOf<Int>()
        for (y in 0 until image.height) for (x in 0 until image.width / 2) {
            if (bitmap.getColor(x, y) and 0xFFFFFF == wanted && bitmap.getColor(x, y) ushr 24 == 0xFF) rows += y
        }
        assertTrue(rows.isNotEmpty(), "a dot in $color is drawn")
        return (rows.min() + rows.max()) / 2f
    }

    private fun save(image: Image, name: String) {
        val file = File(screenshots, name)
        file.writeBytes(image.encodeToData(EncodedImageFormat.PNG)!!.bytes)
        println("wrote ${file.absolutePath}")
    }

    private fun <T> ImageComposeScene.closing(block: (ImageComposeScene) -> T): T = try {
        block(this)
    } finally {
        close()
    }
}
