package atrium.app.editor

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumTheme

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerButton
import androidx.compose.ui.input.pointer.PointerButtons
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.unit.Density
import atrium.app.Point
import atrium.app.SettingsStore
import atrium.app.ink.LocalInkTint
import atrium.app.ink.inksFor
import atrium.app.player.SceneMap
import atrium.app.session.Session
import atrium.app.ui.Appearance
import atrium.engine.Bout
import atrium.engine.ChannelMode
import atrium.engine.Command
import atrium.engine.Document
import atrium.engine.EditHistory
import atrium.engine.EmitterKind
import atrium.engine.Engine
import atrium.engine.HeadTrackingStatus
import atrium.engine.NoHandle
import atrium.engine.Outcome
import atrium.engine.Output
import atrium.engine.Position
import atrium.engine.Preset
import atrium.engine.RenderMode
import atrium.engine.SceneDescription
import atrium.engine.SceneFile
import atrium.engine.SceneKind
import atrium.engine.SoundLayer
import atrium.engine.SourceDescription
import atrium.engine.SourceSignal
import atrium.engine.SourceTelemetry
import atrium.engine.Take
import atrium.engine.Telemetry
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image
import java.io.File
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * A generated sound's layers seen, drawn without a window from the recipe "Calm 2, spread"
 * (`scenes/recipe-calm-2-spread.yaml`): its colour placed above it, its pings ahead-left, its
 * swoosh behind-right and higher, its chords where it is. The Layers tree, the editor's map with
 * a layer selected, the inspector's layer controls and the player's 3D map. The pictures go to
 * `build/screenshots`, to be looked at; the tests press and drag over them where a click or a
 * drag decides something.
 */
class LayerPlacesPictureTest {
    private val screenshots = File("examples/compose-scene/build/screenshots").apply { mkdirs() }

    private class Memory : SettingsStore {
        override fun read(key: String): String? = null
        override fun write(key: String, value: String) {}
    }

    /** An engine that records the layer places asked of it and reports them back in its description. */
    private class Recording(var described: SceneDescription) : Engine(NoHandle) {
        val places = mutableListOf<Pair<String, Position?>>()
        override fun history(document: Document) = EditHistory(emptyList(), emptyList())
        override fun unsaved() = places.isNotEmpty()
        override fun scene() = described
        override fun execute(command: Command): Outcome = record(command)
        override fun executeMerged(command: Command, gesture: String): Outcome = record(command)
        private fun record(command: Command): Outcome {
            if (command is Command.LayerPlace) {
                places += command.layer to command.place
                described = described.copy(sources = described.sources.map { sound -> sound.copy(layers = sound.layers.map { if (it.key == command.layer) it.copy(offset = command.place) else it }) })
            }
            return Outcome(changed = true, step = null, created = null)
        }
    }

    private val listener = Position(0f, 0f, 1.2f)

    private val calm = SourceDescription(
        "pad", 0u, 360f, -60f, "Calm 2", "Recipes", "#ff6b35", Position(0f, 2f, 1.2f), 55f, 1f, EmitterKind.OBJECT, null, 0f, 360f,
        Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(),
        listOf(
            SoundLayer("chords", "chords", 0f, false, false, null, "#ff6b35", false),
            SoundLayer("colour", "colour", 0f, false, false, Position(0f, 0f, 1.5f), "#ff9d75", false),
            SoundLayer("pings", "pings", 0f, false, false, Position(-2f, -.5f, 0f), "#ffc107", false),
            SoundLayer("swoosh", "swoosh", -3f, false, false, Position(1.2f, -2.6f, .6f), "#ce93d8", false),
        ),
        true,
        false,
    )
    private val air = SourceDescription(
        "air", 1u, 360f, -60f, "Air", "Bed", "#4fc3f7", Position(3.5f, -2.5f, 1.2f), 18f, 1f, EmitterKind.OBJECT, null, 0f, 360f,
        Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), emptyList(), false, false,
    )
    private val river = SourceDescription(
        "river", 2u, 360f, -60f, "River", "Water", "#26c6da", Position(-4f, -3f, 0f), 50f, 1f, EmitterKind.OBJECT, null, 0f, 360f,
        Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(),
        listOf(SoundLayer("rush", "rush", 0f, false, false, null, "#26c6da", false), SoundLayer("babble", "babble", 0f, false, false, null, "#7dd9e6", false)),
        false,
        false,
    )
    private val described = SceneDescription(SceneKind.LISTENING, null, 6f, 4f, 20f, 50f, listener, listOf(calm, air, river), emptyList(), emptyList())
    private val file = SceneFile("recipe-calm-2-spread", "scenes/recipe-calm-2-spread.yaml", "recipe: Calm 2, spread", SceneKind.LISTENING, false, emptyList())

    /** The pings struck: most of the sound's power is theirs for a moment, the swoosh swelling under them. */
    private val telemetry = Telemetry(
        sources = listOf(
            SourceTelemetry("pad", 0u, calm.position, -4f, false, Position(1f, 0f, 0f), SourceSignal(.8f, .3f, .3f, listOf(.25f, .2f, .7f, .3f)), 0u, 0f, 0f),
            SourceTelemetry("air", 1u, air.position, -6f, false, Position(1f, 0f, 0f), SourceSignal(.5f, .1f, .6f, listOf(.5f)), 0u, 0f, 0f),
            SourceTelemetry("river", 2u, river.position, -8f, false, Position(1f, 0f, 0f), SourceSignal(.6f, .5f, .2f, listOf(.4f, .4f)), 0u, 0f, 0f),
        ),
        peaksDb = listOf(-20f, -20f),
        output = Output(RenderMode.HRTF, ChannelMode.STEREO),
        channelsInUse = emptyList(),
        volume = 1f,
        listenerFacing = Position(0f, 1f, 0f),
        headTracking = HeadTrackingStatus.OFF,
    )

    private val pings = Selection(setOf(layerId("pad", "pings")))

    private fun session(engine: Recording? = null) = Session(Memory()).apply {
        this.engine = engine
        description = engine?.scene() ?: described
    }

    @Composable
    private fun Paper(appearance: Appearance, tint: Color? = null, content: @Composable () -> Unit) {
        AtriumTheme(appearance) {
            CompositionLocalProvider(LocalInkTint provides tint) {
                Box(Modifier.fillMaxSize().background(AtriumTokens.current.surface)) { content() }
            }
        }
    }

    // The Layers tree: Calm 2 open to its layers, each in its colour, the placed ones marked, the pings selected.

    @Composable
    private fun Tree(selection: Selection, onSelection: (Selection) -> Unit) {
        val state = LayerTreeState().apply {
            toggleOpen("pad")
            toggleOpen("river")
        }
        Column(Modifier.fillMaxSize()) {
            LayerTreeList(
                listOf(calm, air, river),
                strengths = listOf(.7f, .2f, .5f),
                layerLevels = mapOf("pad" to listOf(.5f, .45f, .9f, .6f), "river" to listOf(.6f, .5f)),
                selection = selection,
                state = state,
                onSelection = onSelection,
                onMute = {},
                onLayerMute = { _, _ -> },
                onRegroup = { },
                onTyping = {},
            )
        }
    }

    @Test
    fun theLayersTreeShowsEachLayerInItsColourAndMarksThePlacedOnes() {
        for ((name, appearance) in listOf("layers-tree-places.png" to Appearance.Light, "layers-tree-places-dark.png" to Appearance.Dark)) {
            val image = ImageComposeScene(300 * 2, 360 * 2, Density(2f)) { Paper(appearance) { Tree(pings) {} } }.closing { it.render() }
            save(image, name)
            for (color in listOf("#ff9d75", "#ffc107", "#ce93d8", "#7dd9e6")) assertTrue(rowOf(image, color) > 0f, "a dot in $color")
        }
    }

    /** A click on a layer's row selects that layer alone. */
    @Test
    fun aClickOnALayerRowSelectsIt() {
        val asked = mutableListOf<Selection>()
        ImageComposeScene(300 * 2, 360 * 2, Density(2f)) { Paper(Appearance.Light) { Tree(Selection(setOf("air"))) { asked += it } } }.closing { scene ->
            val image = scene.render()
            click(scene, Offset(400f, rowOf(image, "#ce93d8")))
        }
        assertEquals(listOf(Selection(setOf(layerId("pad", "swoosh")))), asked)
    }

    // The editor's map.

    private val mapWidth = 700
    private val mapHeight = 520

    /** Where the editor's map at its first framing draws a point [world] metres from the listener, in the picture's pixels. */
    private fun onMap(world: Point): Offset {
        val reach = reachFor(described.sources.map { Point(it.position.x - listener.x, it.position.y - listener.y) })
        return MapFrame().view(Size(mapWidth * 2f, mapHeight * 2f), reach).toScreen(world)
    }

    @Test
    fun theMapDrawsPlacedLayersJoinedToTheirSound() {
        for ((name, appearance, selection) in listOf(
            Triple("map-layers.png", Appearance.Light, pings),
            Triple("map-layers-dark.png", Appearance.Dark, pings),
            Triple("map-layers-sound.png", Appearance.Light, Selection(setOf("pad"))),
            Triple("map-layers-none.png", Appearance.Light, Selection()),
        )) {
            val session = session()
            val image = ImageComposeScene(mapWidth * 2, mapHeight * 2, Density(2f)) {
                Paper(appearance) { EditorMap(session, listOf(.7f, .2f, .5f), selection, {}, Carry<Preset>(), Modifier.fillMaxSize()) }
            }.closing { scene ->
                // The map learns its size from the first frame and draws to it from the second.
                scene.render(0)
                scene.render(16_000_000)
            }
            save(image, name)
        }
    }

    /** A placed layer dragged on the map moves it alone: its new offset is the pointer less its sound, keeping its height. */
    @Test
    fun draggingAPlacedLayerMovesOnlyItsOffset() {
        val engine = Recording(described)
        val session = session(engine)
        var selection by mutableStateOf(Selection())
        ImageComposeScene(mapWidth * 2, mapHeight * 2, Density(2f)) {
            Paper(Appearance.Light) { EditorMap(session, listOf(.7f, .2f, .5f), selection, { selection = it }, Carry<Preset>(), Modifier.fillMaxSize()) }
        }.closing { scene ->
            scene.render()
            drag(scene, from = onMap(Point(-2f, 1.5f)), to = onMap(Point(-3f, 3f)))
            save(scene.render(clock), "map-layers-dragged.png")
        }
        assertEquals(Selection(setOf(layerId("pad", "pings"))), selection, "the drag selected the layer it took")
        val (key, last) = engine.places.last()
        assertEquals("pings", key)
        assertTrue(abs(last!!.x + 3f) < .05f && abs(last.y - 1f) < .05f && last.z == 0f, "the pings are now ${last.x}, ${last.y}, ${last.z} from their sound")
        assertTrue(engine.places.all { it.first == "pings" }, "no other layer moved")
        assertEquals(last, session.description!!.sources.first().layers.first { it.key == "pings" }.offset, "the drag's end is read back")
    }

    /** A layer placed apart while the map is shown can be dragged at once, without the map being built again. */
    @Test
    fun aLayerJustPlacedApartCanBeDraggedAtOnce() {
        val engine = Recording(described)
        val session = session(engine)
        var selection by mutableStateOf(Selection(setOf(layerId("pad", "chords"))))
        ImageComposeScene(mapWidth * 2, mapHeight * 2, Density(2f)) {
            Paper(Appearance.Light) { EditorMap(session, listOf(.7f, .2f, .5f), selection, { selection = it }, Carry<Preset>(), Modifier.fillMaxSize()) }
        }.closing { scene ->
            scene.render(0)
            scene.render(16_000_000)
            // As the inspector's Place apart does: a metre east of its sound.
            session.placeLayer(calm, calm.layers.first(), firstPlaceApart(calm.layers))
            scene.render(32_000_000)
            drag(scene, from = onMap(Point(1f, 2f)), to = onMap(Point(2f, 3.5f)))
        }
        val (key, last) = engine.places.last()
        assertEquals("chords", key)
        assertTrue(abs(last!!.x - 2f) < .05f && abs(last.y - 1.5f) < .05f, "the chords are now ${last.x}, ${last.y} from their sound")
    }

    // The inspector.

    @Test
    fun theInspectorShowsALayersControls() {
        for ((name, selection, appearance) in listOf(
            Triple("inspector-layer.png", pings, Appearance.Light),
            Triple("inspector-layer-dark.png", pings, Appearance.Dark),
            Triple("inspector-layer-unplaced.png", Selection(setOf(layerId("pad", "chords"))), Appearance.Light),
            Triple("inspector-layer-river.png", Selection(setOf(layerId("river", "babble"))), Appearance.Light),
            Triple("inspector-sound-layers.png", Selection(setOf("pad")), Appearance.Light),
            Triple("inspector-river-layers.png", Selection(setOf("river")), Appearance.Light),
        )) {
            val session = session()
            val image = ImageComposeScene(320 * 2, 900 * 2, Density(2f)) {
                Paper(appearance) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) { Inspector(session, file, selection, Modifier.fillMaxWidth()) }
                }
            }.closing { it.render() }
            save(image, name)
        }
    }

    // The player's 3D map.

    @Test
    fun thePlayersMapShowsEveryLayer() {
        val inks = inksFor(file, described, telemetry)
        assertEquals(4, inks.first().layers.size)
        for ((name, appearance, tint) in listOf(
            Triple("scene-map-layers.png", Appearance.Light, null),
            Triple("scene-map-layers-dark.png", Appearance.Dark, null),
            Triple("scene-map-layers-mono.png", Appearance.Light, Color.Black),
        )) {
            val image = ImageComposeScene(520 * 2, 520 * 2, Density(2f)) { Paper(appearance, tint) { SceneMap(telemetry, inks, Modifier.fillMaxSize()) } }.closing { it.render() }
            save(image, name)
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
        // Small steps, as a hand moves a mouse: the drag starts past the touch slop.
        val steps = 60
        for (step in 1..steps) {
            clock += 8_000_000
            val at = from + (to - from) * (step / steps.toFloat())
            scene.sendPointerEvent(PointerEventType.Move, at, timeMillis = clock / 1_000_000, buttons = PointerButtons(isPrimaryPressed = true))
            scene.render(clock)
        }
        scene.sendPointerEvent(PointerEventType.Release, to, timeMillis = clock / 1_000_000, buttons = PointerButtons(), button = PointerButton.Primary)
        clock += 16_000_000
        scene.render(clock)
    }

    /** The middle, top to bottom, of the pixels drawn exactly in [color] in the left half: a dot, so its row. */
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
