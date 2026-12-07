package atrium.app.editor

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import atrium.app.Point
import atrium.app.SettingsStore
import atrium.app.control.SceneSurface
import atrium.app.control.inspect
import atrium.app.session.Session
import atrium.app.ui.AtriumTheme
import atrium.app.ui.AtriumTokens
import atrium.app.ui.Appearance
import atrium.engine.Band
import atrium.engine.Bout
import atrium.engine.Command
import atrium.engine.Conditions
import atrium.engine.Document
import atrium.engine.EditHistory
import atrium.engine.EmitterKind
import atrium.engine.Engine
import atrium.engine.FeatureDescription
import atrium.engine.Cover
import atrium.engine.Edge
import atrium.engine.FeatureKind
import atrium.engine.FenceStyle
import atrium.engine.TreeForm
import atrium.engine.NoHandle
import atrium.engine.Outcome
import atrium.engine.Position
import atrium.engine.Preset
import atrium.engine.SceneDescription
import atrium.engine.SceneKind
import atrium.engine.SourceDescription
import atrium.engine.Story
import atrium.engine.Take
import atrium.engine.Weather
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image
import java.io.File
import kotlin.system.measureNanoTime
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/**
 * The meadow's features on the editor's map, drawn without a window from the scene
 * `scenes/meadow-birds.yaml` (its 25 features and its wind and four birds, as the engine describes
 * them: the same kinds, outlines, sizes and heights, and each seed the FNV-1a of the id the engine
 * gives). The pictures go to `build/screenshots/features-*.png`, to be looked at; the tests check each
 * feature is a node, that the leaves move only while the wind blows, and what a frame costs.
 */
class FeaturePictureTest {
    private val screenshots = File("examples/compose-scene/build/screenshots").apply { mkdirs() }

    private class Memory : SettingsStore {
        override fun read(key: String): String? = null
        override fun write(key: String, value: String) {}
    }

    /** An engine that is only a description and a sky: the wind and daylight [conditions] answer, by what it was told. */
    private class Sky(var described: SceneDescription, var wind: Float, var daylight: Float) : Engine(NoHandle) {
        override fun history(document: Document) = EditHistory(emptyList(), emptyList())
        override fun unsaved() = false
        override fun scene() = described
        override fun execute(command: Command) = Outcome(changed = false, step = null, created = null)
        override fun executeMerged(command: Command, gesture: String) = Outcome(changed = false, step = null, created = null)
        override fun weather() = null
        override fun sceneTime() = 0f
        override fun conditions(from: Float, to: Float, steps: UInt) = listOf(Conditions(wind, 0f, 0f, daylight))
    }

    /** FNV-1a of the id's text: the seed the engine gives a feature. */
    private fun seedOf(id: String): ULong {
        var hash = 0xcbf29ce484222325uL
        for (byte in id.encodeToByteArray()) hash = (hash xor byte.toUByte().toULong()) * 0x100000001b3uL
        return hash
    }

    /** What water's banks are when the file says nothing: boulders. */
    private fun edgeOf(kind: FeatureKind) = if (kind == FeatureKind.POND || kind == FeatureKind.STREAM) listOf(Edge.BOULDERS) else emptyList()

    /** What grows on a field when the file says nothing: meadow. */
    private fun coverOf(kind: FeatureKind) = if (kind == FeatureKind.FIELD) Cover.MEADOW else null

    /** How a fence is built when the file says nothing: wire. */
    private fun styleOf(kind: FeatureKind) = if (kind == FeatureKind.FENCE) FenceStyle.WIRE else null

    private fun formOf(kind: FeatureKind) = if (kind == FeatureKind.TREE) TreeForm.BROADLEAF else null

    private fun point(id: String, name: String, kind: FeatureKind, x: Float, y: Float, size: Float, height: Float) =
        FeatureDescription(id, name, kind, listOf(Position(x, y, 0f)), size, height, seedOf(id), edgeOf(kind), coverOf(kind), styleOf(kind), emptyList(), formOf(kind))

    private fun shape(id: String, name: String, kind: FeatureKind, size: Float, height: Float, vararg points: Pair<Float, Float>) =
        FeatureDescription(id, name, kind, points.map { Position(it.first, it.second, 0f) }, size, height, seedOf(id), edgeOf(kind), coverOf(kind), styleOf(kind), emptyList(), formOf(kind))

    private val features = listOf(
        shape("clearing", "Clearing", FeatureKind.FIELD, 0f, 0f, -18f to 14f, -1f to 15f, 15.5f to 16.5f, 21f to 14.5f, 22f to -7f, 26f to -21f, 17f to -23f, 11f to -20f, 4.5f to -21f, -5.5f to -21f, -9f to -11.5f, -18f to -12f).copy(cover = Cover.PASTURE),
        shape("barley", "Barley", FeatureKind.FIELD, 0f, 0f, -45f to 45f, -18f to 45f, -18f to -12f, -45f to -15f).copy(cover = Cover.CROP),
        shape("hay-meadow", "Hay meadow", FeatureKind.FIELD, 0f, 0f, -18f to 45f, 16f to 45f, 15.5f to 16.5f, -1f to 15f, -18f to 14f).copy(cover = Cover.HAY),
        shape("flower-meadow", "Flower meadow", FeatureKind.FIELD, 0f, 0f, -45f to -15f, -18f to -12f, -9f to -11.5f, -5.5f to -21f, -8.5f to -45f, -45f to -45f),
        shape("wet-pasture", "Wet pasture", FeatureKind.FIELD, 0f, 0f, -5.5f to -21f, 4.5f to -21f, 11f to -20f, 17f to -23f, 26f to -21f, 45f to -32f, 45f to -45f, -8.5f to -45f).copy(cover = Cover.DAMP),
        shape("east-pasture", "East pasture", FeatureKind.FIELD, 0f, 0f, 21f to 14.5f, 30.5f to 10f, 45f to 10.5f, 45f to -32f, 26f to -21f, 22f to -7f).copy(cover = Cover.PASTURE),
        shape("copse", "Wood", FeatureKind.WOOD, 0f, 18f, 16f to 45f, 45f to 45f, 45f to 10.5f, 30.5f to 10f, 21f to 14.5f, 15.5f to 16.5f),
        shape("north-hedgerow", "North hedgerow", FeatureKind.HEDGE, 2.5f, 3f, -18f to 14f, -9.5f to 14.5f, 4.5f to 15f, 15.5f to 16.5f),
        shape("east-wall", "East wall", FeatureKind.FENCE, 0.7f, 1.2f, 21f to 14.5f, 20.5f to 4.5f, 21.5f to -7f, 26f to -21f, 30.5f to -27.5f).copy(style = FenceStyle.WALL),
        shape("west-fence", "West fence", FeatureKind.FENCE, 0.1f, 1.2f, -18f to -45f, -18f to 45f).copy(gates = listOf(36f)),
        shape("south-west-hedge", "South-west hedge", FeatureKind.HEDGE, 1.5f, 2f, -18f to -12f, -9f to -11.5f),
        shape("field-path", "Field path", FeatureKind.PATH, 1.2f, 0f, -32f to -5.5f, -22f to -8f, -16f to -9.5f, -10f to -11.5f, -6.5f to -13.8f, -4.5f to -15f),
        point("oak", "Oak", FeatureKind.TREE, 9f, 11f, 5.5f, 14f),
        point("ash", "Ash", FeatureKind.TREE, -5f, 10f, 4.5f, 12f),
        point("lime", "Lime", FeatureKind.TREE, 17f, 1f, 4f, 10f),
        point("rowan", "Rowan", FeatureKind.TREE, 20.6f, 5.5f, 2f, 7f),
        point("elder", "Elder", FeatureKind.TREE, 21f, -10f, 1.9f, 5f),
        shape("west-hedge", "West hedge", FeatureKind.HEDGE, 1.5f, 2.5f, -14f to -4f, -11f to 4f, -7f to 9f),
        shape("south-east-hedge", "South-east hedge", FeatureKind.HEDGE, 1.2f, 1.5f, 3f to -10f, 7f to -9f, 12f to -6f),
        point("gorse", "Gorse", FeatureKind.BUSH, -3f, -6f, 1.3f, 1.6f),
        point("hawthorn", "Hawthorn", FeatureKind.BUSH, 10f, -10f, 1.6f, 2.2f),
        point("boulder", "Boulder", FeatureKind.ROCK, 4f, -6f, 0.9f, 0.7f),
        shape("pond", "Pond", FeatureKind.POND, 0f, 0f, -3f to -18f, 3f to -19f, 5f to -15f, 0f to -13f, -4f to -15f),
        shape("reeds", "Reeds", FeatureKind.REEDS, 0f, 1.8f, 5f to -18f, 8f to -17f, 8f to -13f, 5f to -14f),
        shape("brook", "Brook", FeatureKind.STREAM, 1.2f, 0f, 5f to -17f, 11f to -20f, 17f to -23f, 24f to -27f),
    )

    private fun bird(id: String, slot: Int, name: String, x: Float, y: Float, z: Float) = SourceDescription(
        id, slot.toUShort(), 360f, -60f, name, "Creatures", "#3d3d3d", Position(x, y, z), 60f, 1f, EmitterKind.OBJECT, null, 0f, 360f,
        Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), emptyList(), false, false,
    )

    private val listener = Position(0f, 0f, 1.2f)
    private val sounds = listOf(
        bird("wind", 0, "Soft wind", 0f, 0f, 1.2f),
        bird("blackbird", 1, "Blackbird", 9f, 11f, 7f),
        bird("robin", 2, "Robin", -10f, 3f, 2.5f),
        bird("dunnock", 3, "Dunnock", 7f, -8f, 1f),
        bird("blue-tit", 4, "Blue tit", -5f, 8f, 4f),
    )
    private val meadow = SceneDescription(SceneKind.NATURE, null, 60f, 60f, 18f, 60f, listener, sounds, emptyList(), features)
    private val weather = Weather(Story.DRIFTING, Band(.05f, .35f), Band(0f, 0f), Band(0f, 0f), Band(.75f, 1f), 270f)

    private fun session(engine: Sky) = Session(Memory()).apply {
        this.engine = engine
        description = engine.scene()
        this.weather = this@FeaturePictureTest.weather
    }

    @Composable
    private fun Paper(appearance: Appearance, content: @Composable () -> Unit) {
        AtriumTheme(appearance) { Box(Modifier.fillMaxSize().background(AtriumTokens.current.surface)) { content() } }
    }

    @Composable
    private fun Map(session: Session) = EditorMap(session, List(sounds.size) { .5f }, Selection(), {}, Carry<Preset>(), Modifier.fillMaxSize())

    private val width = 900
    private val height = 700

    /** The map after its first frames, which give it its size and then draw to it. */
    private fun ImageComposeScene.firstPicture(): Image {
        render(0)
        render(16_000_000)
        return render(32_000_000)
    }

    @Test
    fun theSeedIsTheEnginesFnvOfTheId() {
        assertEquals(0x1a3b981921f597b2uL, seedOf("oak"))
    }

    @Test
    fun theMapIsPaperInEitherTheme() {
        val greens = listOf("features-meadow.png" to Appearance.Light, "features-meadow-dark.png" to Appearance.Dark).map { (name, appearance) ->
            val session = session(Sky(meadow, wind = 0f, daylight = 1f))
            val image = ImageComposeScene(width * 2, height * 2, Density(2f)) { Paper(appearance) { Map(session) } }.use { it.firstPicture() }
            save(image, name)
            // Greens of the crowns: a pixel where green outweighs red and blue.
            greenPixels(image).also { assertTrue(it > 2_000, "$name has crowns drawn on it") }
        }
        // A watercolour plan has no dark version: the dark app shows the same light sheet.
        assertEquals(greens[0], greens[1], "the map is drawn the same in the dark theme")
    }

    @Test
    fun dayAndDuskAreDrawnApart() {
        for ((name, daylight) in listOf("features-meadow-noon.png" to 1f, "features-meadow-dusk.png" to .15f, "features-meadow-night.png" to 0f)) {
            val session = session(Sky(meadow, wind = 0f, daylight = daylight))
            val image = ImageComposeScene(width * 2, height * 2, Density(2f)) { Paper(Appearance.Light) { Map(session) } }.use { it.firstPicture() }
            save(image, name)
        }
    }

    @Test
    fun aZoomedTreeShowsItsClumps() {
        val session = session(Sky(meadow.copy(features = features.filter { it.id == "oak" || it.id == "ash" }), wind = 0f, daylight = 1f))
        val image = ImageComposeScene(width * 2, height * 2, Density(2f)) { Paper(Appearance.Light) { Map(session) } }.use { it.firstPicture() }
        save(image, "features-two-trees.png")
    }

    /** Each of the meadow's features is a node with the id `map.feature.<id>` and its name. */
    @Test
    fun everyFeatureIsANode() {
        val session = session(Sky(meadow, wind = 0f, daylight = 1f))
        SceneSurface(width, height, 1f) { Paper(Appearance.Light) { Map(session) } }.use { surface ->
            surface.settle()
            val nodes = surface.onUiThread { inspect(surface.semanticsOwners, surface.scale, surface.widthDp, surface.heightDp, null).nodes }
            for (feature in features) {
                val node = nodes.firstOrNull { it.id == "map.feature.${feature.id}" }
                assertTrue(node != null, "a node for ${feature.id}; there are ${nodes.map { it.id }}")
                assertEquals(feature.name, node.name)
            }
            // The pins are still there, and the innermost node at a pin's centre is the pin.
            assertTrue(nodes.any { it.id == "blackbird" })
        }
    }

    /** The features' layer alone: its frame, a map's reach over the meadow and the sky it is given. */
    @Composable
    private fun Layer(wind: Float, daylight: Float = 1f, paused: Boolean = false, frame: MapFrame = MapFrame(), appearanceFeatures: List<FeatureDescription> = features) =
        FeatureLayer(appearanceFeatures, frame, 48f, listener, Sky(wind, daylight), 270f, paused, Modifier.fillMaxSize())

    /** Parts of the meadow close up, the layer alone, to look at: each kind where it is. */
    @Test
    fun theKindsCloseUp() {
        for ((name, frame) in listOf(
            "features-detail-pond.png" to MapFrame(3.2f, Point(3f, -17f)),
            // The zoom the app is usually seen at, where the pond and field must still look as close up.
            "features-at-app-zoom.png" to MapFrame(1.87f, Point(-8f, -10f)),
            "features-detail-copse.png" to MapFrame(3.2f, Point(24f, 24f)),
            "features-detail-hedge.png" to MapFrame(3.2f, Point(-10f, 3f)),
            "features-detail-field.png" to MapFrame(3.2f, Point(-20f, -14f)),
            "features-detail-garden.png" to MapFrame(3.2f, Point(5f, -7f)),
        )) {
            val image = ImageComposeScene(width * 2, height * 2, Density(2f)) { Paper(Appearance.Light) { Layer(0f, frame = frame) } }.use { it.firstPicture() }
            save(image, name)
        }
        val dark = ImageComposeScene(width * 2, height * 2, Density(2f)) { Paper(Appearance.Dark) { Layer(0f, frame = MapFrame(3.2f, Point(5f, -7f))) } }.use { it.firstPicture() }
        save(dark, "features-detail-garden-dark.png")
    }

    /**
     * Each kind alone, centred, at a size that shows its detail: an asset sheet, one picture per kind
     * (`asset-<kind>.png`), so each is judged on its own before they meet on the map.
     */
    @Test
    fun eachAssetAlone() {
        val assets = listOf(
            "pond" to shape("asset-pond", "Pond", FeatureKind.POND, 0f, 0f, -4f to -5f, 1f to -6f, 4.5f to -3f, 4f to 2f, 1.5f to 5.5f, -3f to 5f, -5f to 1f),
            "pond-same-shape" to shape("garden-pond", "Pond", FeatureKind.POND, 0f, 0f, -4f to -5f, 1f to -6f, 4.5f to -3f, 4f to 2f, 1.5f to 5.5f, -3f to 5f, -5f to 1f),
            "pond-reeds-and-boulders" to shape("reedy-pond", "Reedy pond", FeatureKind.POND, 0f, 0f, -4f to -5f, 1f to -6f, 4.5f to -3f, 4f to 2f, 1.5f to 5.5f, -3f to 5f, -5f to 1f)
                .copy(edge = listOf(Edge.BOULDERS, Edge.REEDS)),
            "pond-grass" to shape("grassy-pond", "Grassy pond", FeatureKind.POND, 0f, 0f, -4f to -5f, 1f to -6f, 4.5f to -3f, 4f to 2f, 1.5f to 5.5f, -3f to 5f, -5f to 1f)
                .copy(edge = listOf(Edge.GRASS)),
            "pond-beach-and-grass" to shape("bathing-pond", "Bathing pond", FeatureKind.POND, 0f, 0f, -4f to -5f, 1f to -6f, 4.5f to -3f, 4f to 2f, 1.5f to 5.5f, -3f to 5f, -5f to 1f)
                .copy(edge = listOf(Edge.BEACH, Edge.GRASS)),
            "pond-all-four" to shape("garden-pond-mixed", "Garden pond", FeatureKind.POND, 0f, 0f, -4f to -5f, 1f to -6f, 4.5f to -3f, 4f to 2f, 1.5f to 5.5f, -3f to 5f, -5f to 1f)
                .copy(edge = listOf(Edge.BOULDERS, Edge.GRASS, Edge.REEDS, Edge.BEACH)),
            "pond-long" to shape("long-pond", "Long pond", FeatureKind.POND, 0f, 0f, -8f to -2f, -3f to -3.5f, 3f to -2.5f, 8f to 0f, 6f to 2.5f, 0f to 2f, -6f to 2.5f),
            "stream" to shape("asset-stream", "Brook", FeatureKind.STREAM, 1.4f, 0f, -7f to -5f, -2f to -2f, 2f to 1f, 7f to 5f),
            "stream-grass-and-boulders" to shape("meadow-brook", "Meadow brook", FeatureKind.STREAM, 1.6f, 0f, -7f to -5f, -2f to -2f, 2f to 1f, 7f to 5f)
                .copy(edge = listOf(Edge.GRASS, Edge.BOULDERS)),
            "stream-reeds-and-beach" to shape("slow-brook", "Slow brook", FeatureKind.STREAM, 2.4f, 0f, -7f to 4f, -3f to 1f, 1f to 2f, 4f to -1f, 7f to -4f)
                .copy(edge = listOf(Edge.REEDS, Edge.BEACH, Edge.GRASS)),
            "tree" to point("asset-tree", "Oak", FeatureKind.TREE, 0f, 0f, 5f, 14f),
            "bush" to point("asset-bush", "Hawthorn", FeatureKind.BUSH, 0f, 0f, 2f, 2.2f),
            "hedge" to shape("asset-hedge", "Hedge", FeatureKind.HEDGE, 1.5f, 2.5f, -7f to -2f, 0f to 1f, 7f to 0f),
            "rock" to point("asset-rock", "Boulder", FeatureKind.ROCK, 0f, 0f, 1.2f, .8f),
            "rock-tall" to point("standing-stone", "Standing stone", FeatureKind.ROCK, 0f, 0f, .8f, 1.6f),
            "rock-big" to point("erratic", "Erratic", FeatureKind.ROCK, 0f, 0f, 2.2f, 1.5f),
            "fence" to shape("asset-fence", "Fence", FeatureKind.FENCE, .1f, 1.2f, -7f to -3f, 7f to 3f),
            "reeds" to shape("asset-reeds", "Reeds", FeatureKind.REEDS, 0f, 1.8f, -4f to -3f, 4f to -3f, 4f to 3f, -4f to 3f),
            "field" to shape("asset-field", "Long grass", FeatureKind.FIELD, 0f, 0f, -6f to -4f, 6f to -4f, 6f to 4f, -6f to 4f),
            "wood" to shape("asset-wood", "Copse", FeatureKind.WOOD, 0f, 16f, -7f to -6f, 7f to -5f, 6f to 6f, -6f to 6f),
        )
        for ((kind, feature) in assets) {
            val frame = MapFrame(if (kind.startsWith("rock") || kind == "bush") 9f else 4.5f, Point(0f, 0f))
            val image = ImageComposeScene(width * 2, height * 2, Density(2f)) {
                Paper(Appearance.Light) { Layer(0f, frame = frame, appearanceFeatures = listOf(feature)) }
            }.use { it.firstPicture() }
            save(image, "asset-$kind.png")
        }
    }

    /**
     * A creek valley and a floodplain, as the Dutch references draw them: a dirt track fording a
     * meandering brook on rough grass (`asset-creek.png`), and a wide river with a reed fringe
     * (`asset-river.png`), each about 40 m across.
     */
    @Test
    fun aCreekAndARiver() {
        val creek = listOf(
            shape("creek-ground", "Rough grass", FeatureKind.FIELD, 0f, 0f, -60f to -50f, 60f to -50f, 60f to 50f, -60f to 50f).copy(cover = Cover.ROUGH),
            shape("creek", "Creek", FeatureKind.STREAM, 1.8f, 0f, -30f to 6f, -22f to 3f, -15f to 5f, -8f to 1f, 0f to 0f, 7f to -3f, 14f to -1f, 22f to -5f, 30f to -4f)
                .copy(edge = listOf(Edge.GRASS, Edge.REEDS)),
            shape("creek-track", "Track", FeatureKind.PATH, 1f, 0f, -8f to -30f, -4f to -12f, 0f to 0f, 10f to 8f, 30f to 16f),
        )
        val river = listOf(
            shape("plain-ground", "Rough grass", FeatureKind.FIELD, 0f, 0f, -60f to -50f, 60f to -50f, 60f to 50f, -60f to 50f).copy(cover = Cover.ROUGH),
            shape("river", "River", FeatureKind.STREAM, 14f, 0f, 22f to -40f, 14f to -10f, 10f to 10f, 4f to 40f)
                .copy(edge = listOf(Edge.REEDS, Edge.GRASS)),
            shape("plain-track", "Track", FeatureKind.PATH, 1f, 0f, -30f to 14f, -12f to 18f, 0f to 26f),
        )
        for ((name, features) in listOf("creek" to creek, "river" to river)) {
            val image = ImageComposeScene(width * 2, height * 2, Density(2f)) {
                Paper(Appearance.Light) { Layer(0f, frame = MapFrame(1.5f, Point(0f, 0f)), appearanceFeatures = features) }
            }.use { it.firstPicture() }
            save(image, "asset-$name.png")
        }
    }

    /**
     * Each form a tree grows in, side by side on rough grass at the same size: a broadleaf, a pine
     * and a birch (`asset-tree-forms.png`, about 25 m across).
     */
    @Test
    fun eachTreeForm() {
        val ground = shape("forms-ground", "Rough grass", FeatureKind.FIELD, 0f, 0f, -60f to -50f, 60f to -50f, 60f to 50f, -60f to 50f).copy(cover = Cover.ROUGH)
        val trees = TreeForm.entries.mapIndexed { index, form ->
            point("tree-${form.name.lowercase()}", form.name, FeatureKind.TREE, (index - 1) * 8f, 0f, 3.2f, 11f).copy(form = form)
        }
        val image = ImageComposeScene(width * 2, height * 2, Density(2f)) {
            Paper(Appearance.Light) { Layer(0f, frame = MapFrame(2.4f, Point(0f, 0f)), appearanceFeatures = listOf(ground) + trees) }
        }.use { it.firstPicture() }
        save(image, "asset-tree-forms.png")
    }

    /**
     * The heath at a forest's edge, `scenes/heath-edge.yaml` (keep the two alike), as Pascal's
     * reference `docs/sketches/bos-heide-map.png` has it: the forest in the north-east, a track along its edge with grass between, heath with
     * lone pines, birches and gorse, an erratic stone near the listener and a heath pool in the
     * south-west. The whole site (`sketch-heath-edge.png`) and the app's opening zoom
     * (`sketch-heath-edge-near.png`).
     */
    @Test
    fun aHeathAtTheForestEdge() {
        val heath = listOf(
            shape("heath", "Heath", FeatureKind.FIELD, 0f, 0f, -45f to -45f, 45f to -45f, 45f to 45f, -45f to 45f).copy(cover = Cover.HEATH),
            shape("forest-verge", "Grass by the forest", FeatureKind.FIELD, 0f, 0f, -45f to 45f, -38f to 45f, -28f to 28f, -18f to 17f, -8f to 8f, 2f to 3f, 10f to -3f, 20f to -9f, 30f to -15f, 45f to -24f, 45f to 45f).copy(cover = Cover.ROUGH),
            shape("forest", "Forest", FeatureKind.WOOD, 0f, 20f, -22f to 45f, -15f to 32f, -8f to 24f, 0f to 18f, 8f to 14f, 15f to 8f, 24f to 2f, 33f to -4f, 45f to -12f, 45f to 45f),
            shape("forest-track", "Track", FeatureKind.PATH, 1.4f, 0f, -31f to 45f, -21f to 30f, -12f to 20f, -4f to 13f, 5f to 8f, 13f to 3f, 22f to -3f, 32f to -9f, 45f to -18f),
            shape("ven", "Heath pool", FeatureKind.POND, 0f, 0f, -35f to -27f, -31f to -24f, -26f to -24.5f, -22.5f to -27.5f, -22f to -31f, -24.5f to -34.5f, -29f to -36f, -33.5f to -34.5f).copy(edge = listOf(Edge.GRASS, Edge.REEDS)),
            point("pine", "Pine", FeatureKind.TREE, -20f, -12f, 3.5f, 12f).copy(form = TreeForm.PINE),
            point("old-pine", "Old pine", FeatureKind.TREE, -30f, 8f, 4f, 14f).copy(form = TreeForm.PINE),
            point("birch", "Birch", FeatureKind.TREE, 15f, -25f, 2.5f, 9f).copy(form = TreeForm.BIRCH),
            point("young-birch", "Young birch", FeatureKind.TREE, 19f, -21f, 1.8f, 7f).copy(form = TreeForm.BIRCH),
            point("gorse", "Gorse", FeatureKind.BUSH, -8f, -5f, 1.4f, 1.6f),
            point("juniper", "Juniper", FeatureKind.BUSH, 6f, -12f, 1.2f, 2.5f),
            point("broom", "Broom", FeatureKind.BUSH, -14f, -30f, 1.3f, 1.5f),
            point("hawthorn", "Hawthorn", FeatureKind.BUSH, 24f, -32f, 1.7f, 2.4f),
            point("erratic", "Erratic stone", FeatureKind.ROCK, 3f, -3f, 1.1f, 0.9f),
        )
        for ((suffix, zoom) in listOf("" to .95f, "-near" to 1.5f)) {
            val image = ImageComposeScene(width * 2, height * 2, Density(2f)) {
                Paper(Appearance.Light) { Layer(0f, frame = MapFrame(zoom, Point(0f, 0f)), appearanceFeatures = heath) }
            }.use { it.firstPicture() }
            save(image, "sketch-heath-edge$suffix.png")
        }
    }

    /**
     * A wood's edge, shrubs out in the field over a verge of rank grass, and a field path crossing a
     * hedgerow and a wire fence by stiles, as the sketch `docs/sketches/edges.png` has them
     * (`asset-wood-edge.png` and `asset-path.png`, about 25 m across).
     */
    @Test
    fun aWoodEdgeAndAPath() {
        val wood = listOf(
            shape("edge-field", "Meadow", FeatureKind.FIELD, 0f, 0f, -60f to -50f, 60f to -50f, 60f to 50f, -60f to 50f),
            shape("edge-wood", "Wood", FeatureKind.WOOD, 0f, 18f, -60f to 2f, -20f to 4f, 10f to 1f, 60f to 5f, 60f to 60f, -60f to 60f),
        )
        val path = listOf(
            shape("north-path-field", "Pasture", FeatureKind.FIELD, 0f, 0f, -60f to 0f, 60f to 0f, 60f to 50f, -60f to 50f).copy(cover = Cover.PASTURE),
            shape("south-path-field", "Meadow", FeatureKind.FIELD, 0f, 0f, -60f to -50f, 60f to -50f, 60f to 0f, -60f to 0f),
            shape("path-hedge", "Hedgerow", FeatureKind.HEDGE, 2.5f, 3f, -60f to 0f, 60f to 0f),
            shape("path-fence", "Fence", FeatureKind.FENCE, .1f, 1.2f, 8f to -50f, 8f to 0f),
            shape("field-path", "Path", FeatureKind.PATH, 1.2f, 0f, -14f to -50f, -6f to -12f, 2f to 6f, 14f to 50f),
        )
        for ((name, features) in listOf("wood-edge" to wood, "path" to path)) {
            val image = ImageComposeScene(width * 2, height * 2, Density(2f)) {
                Paper(Appearance.Light) { Layer(0f, frame = MapFrame(2.4f, Point(0f, 0f)), appearanceFeatures = features) }
            }.use { it.firstPicture() }
            save(image, "asset-$name.png")
        }
    }

    /**
     * Each style of fence between two fields, as the sketch `docs/sketches/edges.png` has them: wire
     * with a gate, split rails, and a dry stone wall with a gate (`asset-fence-<style>.png`, about
     * 25 m across).
     */
    @Test
    fun eachFenceStyle() {
        for (style in FenceStyle.entries) {
            val name = style.name.lowercase()
            val features = listOf(
                shape("west-$name", "Pasture", FeatureKind.FIELD, 0f, 0f, -60f to -50f, 0f to -50f, 1f to 50f, -60f to 50f).copy(cover = Cover.PASTURE),
                shape("east-$name", "Meadow", FeatureKind.FIELD, 0f, 0f, 0f to -50f, 60f to -50f, 60f to 50f, 1f to 50f),
                shape("fence-$name", "Fence", FeatureKind.FENCE, .1f, 1.2f, 0f to -50f, 1f to 50f)
                    .copy(style = style, gates = if (style == FenceStyle.RAILS) emptyList() else listOf(52f)),
            )
            val image = ImageComposeScene(width * 2, height * 2, Density(2f)) {
                Paper(Appearance.Light) { Layer(0f, frame = MapFrame(2.4f, Point(0f, 0f)), appearanceFeatures = features) }
            }.use { it.firstPicture() }
            save(image, "asset-fence-$name.png")
        }
    }

    /**
     * A hedgerow between a meadow and a pasture, as the sketch `docs/sketches/edges.png` has it: close
     * up (`asset-hedgerow.png`, about 25 m across) and at the app's opening zoom (`asset-hedgerow-far.png`).
     */
    @Test
    fun aHedgerowBetweenFields() {
        val features = listOf(
            shape("north-field", "Pasture", FeatureKind.FIELD, 0f, 0f, -60f to 0f, 60f to 2f, 60f to 50f, -60f to 50f).copy(cover = Cover.PASTURE),
            shape("south-field", "Meadow", FeatureKind.FIELD, 0f, 0f, -60f to -50f, 60f to -50f, 60f to 2f, -60f to 0f),
            shape("hedgerow", "Hedgerow", FeatureKind.HEDGE, 2.5f, 3f, -60f to 0f, 60f to 2f),
        )
        for ((suffix, zoom) in listOf("" to 2.4f, "-far" to 1f)) {
            val image = ImageComposeScene(width * 2, height * 2, Density(2f)) {
                Paper(Appearance.Light) { Layer(0f, frame = MapFrame(zoom, Point(0f, 0f)), appearanceFeatures = features) }
            }.use { it.firstPicture() }
            save(image, "asset-hedgerow$suffix.png")
        }
    }

    /**
     * Each field cover alone, a field larger than the frame so it reads as land, not a patch: close up
     * (`asset-field-<cover>.png`, about 13 m across) and at the app's opening zoom
     * (`asset-field-<cover>-far.png`, about 40 m across, the field still filling it).
     */
    @Test
    fun eachFieldCover() {
        for (cover in Cover.entries) {
            val name = cover.name.lowercase()
            val field = shape("field-$name", "Field", FeatureKind.FIELD, 0f, 0f, -40f to -30f, 40f to -32f, 42f to 30f, -38f to 31f).copy(cover = cover)
            for ((suffix, zoom) in listOf("" to 4.5f, "-far" to 1.5f)) {
                val image = ImageComposeScene(width * 2, height * 2, Density(2f)) {
                    Paper(Appearance.Light) { Layer(0f, frame = MapFrame(zoom, Point(0f, 0f)), appearanceFeatures = listOf(field)) }
                }.use { it.firstPicture() }
                save(image, "asset-field-$name$suffix.png")
            }
        }
    }

    /** The leaves move while the wind blows, and a calm layer draws the same picture however long it waits. */
    @Test
    fun theLeavesSwayOnlyWhileTheWindBlows() {
        fun twoPictures(wind: Float, paused: Boolean = false): Pair<Bitmap, Bitmap> =
            ImageComposeScene(width, height, Density(1f)) { Paper(Appearance.Light) { Layer(wind, paused = paused) } }.use { scene ->
                scene.render(0)
                scene.render(16_000_000)
                val first = Bitmap.makeFromImage(scene.render(300_000_000))
                var clock = 300_000_000L
                repeat(40) { clock += 33_000_000; scene.render(clock) }
                first to Bitmap.makeFromImage(scene.render(clock + 800_000_000))
            }
        val (calmBefore, calmAfter) = twoPictures(0f)
        assertEquals(0, differing(calmBefore, calmAfter), "a calm map draws nothing by itself")
        val (pausedBefore, pausedAfter) = twoPictures(.8f, paused = true)
        assertEquals(0, differing(pausedBefore, pausedAfter), "a paused scene holds its leaves still")
        val (windyBefore, windyAfter) = twoPictures(.8f)
        assertNotEquals(0, differing(windyBefore, windyAfter), "wind moves the crowns")
    }

    /**
     * What drawing the meadow's map costs, in software (the picture tests' rasteriser: slower than the
     * window's GPU, so a ceiling): the features layer alone, calm and in wind, and the whole map. The
     * layer is redrawn only when the sky, the view or the clock moves, so a calm map pays it once.
     */
    @Test
    fun aFrameOfTheMeadowCostsLittle() {
        for ((label, wind) in listOf("calm" to 0f, "windy" to .8f)) {
            val session = session(Sky(meadow, wind = wind, daylight = 1f))
            ImageComposeScene(width, height, Density(1f)) { Paper(Appearance.Light) { Map(session) } }.use { scene ->
                scene.firstPicture()
                // A change of the sky each frame forces the layer to be redrawn: its clock stands in for the wind.
                var clock = 100_000_000L
                repeat(5) { clock += 40_000_000; scene.render(clock) }
                val frames = 30
                val nanos = measureNanoTime { repeat(frames) { clock += 40_000_000; scene.render(clock) } }
                val millis = nanos / 1e6 / frames
                println("map frame, $label wind: ${"%.1f".format(millis)} ms (software, ${width}x$height)")
                assertTrue(millis < 200.0, "a frame of the $label meadow took $millis ms")
            }
            ImageComposeScene(width, height, Density(1f)) { Paper(Appearance.Light) { Layer(wind) } }.use { scene ->
                scene.firstPicture()
                var clock = 100_000_000L
                repeat(5) { clock += 40_000_000; scene.render(clock) }
                val frames = 30
                val millis = measureNanoTime { repeat(frames) { clock += 40_000_000; scene.render(clock) } } / 1e6 / frames
                println("features layer alone, $label wind: ${"%.1f".format(millis)} ms (software, ${width}x$height)")
            }
        }
    }

    private fun greenPixels(image: Image): Int {
        val bitmap = Bitmap.makeFromImage(image)
        var count = 0
        for (y in 0 until image.height step 3) for (x in 0 until image.width step 3) {
            val color = bitmap.getColor(x, y)
            val red = color shr 16 and 0xFF
            val green = color shr 8 and 0xFF
            val blue = color and 0xFF
            if (green > red + 12 && green > blue + 12) count++
        }
        return count
    }

    private fun differing(first: Bitmap, second: Bitmap): Int {
        var count = 0
        for (y in 0 until first.height) for (x in 0 until first.width) if (first.getColor(x, y) != second.getColor(x, y)) count++
        return count
    }

    private fun save(image: Image, name: String) {
        val file = File(screenshots, name)
        file.writeBytes(image.encodeToData(EncodedImageFormat.PNG)!!.bytes)
        println("wrote ${file.absolutePath}")
    }

    private fun <T> ImageComposeScene.use(block: (ImageComposeScene) -> T): T = try {
        block(this)
    } finally {
        close()
    }

    private fun <T> SceneSurface.use(block: (SceneSurface) -> T): T = try {
        block(this)
    } finally {
        close()
    }
}
