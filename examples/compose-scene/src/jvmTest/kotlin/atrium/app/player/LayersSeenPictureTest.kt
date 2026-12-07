package atrium.app.player

import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumTheme

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import androidx.compose.foundation.Canvas
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.Stroke
import atrium.app.ink.InkFluid
import atrium.app.ink.drawInk
import atrium.app.ink.InkStyle
import atrium.app.ink.inksFor
import atrium.app.ui.Appearance
import atrium.engine.Bout
import atrium.engine.ChannelMode
import atrium.engine.EmitterKind
import atrium.engine.HeadTrackingStatus
import atrium.engine.Output
import atrium.engine.Position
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
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image
import java.io.File
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.sin
import kotlin.test.assertTrue
import org.jetbrains.skia.Bitmap
import kotlin.math.max
import kotlin.test.Test

/**
 * The recipe "Calm 2, spread" (`scenes/recipe-calm-2-spread.yaml`) in the player, from the values
 * the engine gives: its description as the scene builder makes it (Calm 2 an ambient sound 2 m
 * ahead, its colour placed 1.5 m above it, its pings ahead-left, its swoosh behind-right) and its
 * telemetry at moments of a real offline render (seed 1, `layer_rms` from the engine's own meter):
 * a chord alone, a ping struck, a ping's tail, the swoosh at its peak, the colour at its peak.
 * Each moment is held for some seconds of water, then the ink views and the 3D map are drawn,
 * light and dark, to `build/screenshots/layers-seen/`, to be looked at. In every ink picture each
 * layer that sounds at that moment must be found in its own hue on the side of the listener it
 * is drawn from, and a layer that is silent must not be.
 */
class LayersSeenPictureTest {
    @Test
    fun eachMomentOfCalm2SpreadInEveryView() {
        for (moment in moments) {
            for (appearance in listOf(Appearance.Light, Appearance.Dark)) {
                val tag = if (appearance == Appearance.Light) "light" else "dark"
                for (style in InkStyle.entries) {
                    val name = "${moment.name}-${style.name.lowercase()}-$tag.png"
                    val image = inkPicture(appearance, style, List(HeldFrames) { moment.telemetry })
                    save(image, name)
                    for (layer in moment.seen) assertTrue(inkOf(image, layer) > SeenPixels, "$name: the $layer are not seen (${inkOf(image, layer)} pixels in their hue)")
                    for (layer in moment.unseen) assertTrue(inkOf(image, layer) < SeenPixels / 10, "$name: the silent $layer are seen (${inkOf(image, layer)} pixels in their hue)")
                }
                save(mapPicture(appearance, moment.telemetry), "${moment.name}-map-$tag.png")
            }
        }
    }

    /** Where each layer of the spread is drawn from (screen radians, as `screenDirection`) and how far from that bearing its ink is looked for. */
    private val bearings = mapOf("chords" to (-PI / 2 to .7), "colour" to (-PI / 2 to .7), "pings" to (-2.4981 to .45), "swoosh" to (.4636 to .45))

    /**
     * How many pixels of [image], beyond 300 px from the listener and within the layer's bearing,
     * are inked in the layer's hue (within 35°: where it mixes with the chords' orange the colour's green turns some 30° toward it; and coloured, not the paper's grey).
     */
    private fun inkOf(image: Image, layer: String): Int {
        val (bearing, spread) = bearings.getValue(layer)
        val wanted = hue(layerColors[listOf("chords", "colour", "pings", "swoosh").indexOf(layer)].removePrefix("#").toInt(16))
        val bitmap = Bitmap.makeFromImage(image)
        var count = 0
        for (y in 0 until image.height step 4) for (x in 0 until image.width step 4) {
            val dx = x - image.width / 2.0
            val dy = y - image.height * .42
            if (dx * dx + dy * dy < 300.0 * 300.0) continue
            val off = atan2(dy, dx) - bearing
            if (abs(atan2(sin(off), cos(off))) > spread) continue
            val color = bitmap.getColor(x, y)
            val channels = listOf(color shr 16 and 0xFF, color shr 8 and 0xFF, color and 0xFF)
            if (channels.max() - channels.min() < 25) continue
            val apart = abs(hue(color) - wanted).let { minOf(it, 360.0 - it) }
            if (apart < 35.0) count++
        }
        return count
    }

    private fun hue(color: Int): Double {
        val red = (color shr 16 and 0xFF) / 255.0
        val green = (color shr 8 and 0xFF) / 255.0
        val blue = (color and 0xFF) / 255.0
        val largest = maxOf(red, green, blue)
        val spread = largest - minOf(red, green, blue)
        if (spread == 0.0) return 0.0
        val sector = when (largest) {
            red -> ((green - blue) / spread).mod(6.0)
            green -> (blue - red) / spread + 2
            else -> (red - green) / spread + 4
        }
        return sector * 60.0
    }

    private companion object {
        val screenshots = File("examples/compose-scene/build/screenshots/layers-seen").apply { mkdirs() }

        /** Thirty frames a second, as a display draws the ink. */
        const val FrameSeconds = 1f / 30

        /** Six seconds of water: past what the ink keeps of its first moments. */
        const val HeldFrames = 180

        /** The scene builder's colours for Calm 2's layers, slot 0's `#ff6b35`. */
        val layerColors = listOf("#ff6b35", "#64ff35", "#35c9ff", "#d035ff")

        val listener = Position(10f, 10f, 1.2f)
        private val soundAt = Position(10f, 12f, 1.2f)

        private val calm = SourceDescription(
            "pad", 0u, 360f, -60f, "Calm 2", "Recipes", "#ff6b35", soundAt, 55f, 1f, EmitterKind.FIELD, null, 0f, 360f,
            Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(),
            listOf(
                SoundLayer("chords", "chords", 0f, false, false, null, layerColors[0], false),
                SoundLayer("colour", "colour", 0f, false, false, Position(0f, 0f, 1.5f), layerColors[1], false),
                SoundLayer("pings", "pings", 0f, false, false, Position(-2f, -.5f, 0f), layerColors[2], false),
                SoundLayer("swoosh", "swoosh", 0f, false, false, Position(1.2f, -2.6f, .6f), layerColors[3], false),
            ),
            true,
            false,
        )

        private val air = SourceDescription(
            "air", 1u, 360f, -60f, "Air", "Bed", "#ffc107", soundAt, 17.9f, 1f, EmitterKind.FIELD, null, 0f, 360f,
            Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), emptyList(), false, false,
        )
        private val rumble = SourceDescription(
            "rumble", 2u, 360f, -60f, "Rumble", "Bed", "#ce93d8", soundAt, 29.8f, 1f, EmitterKind.FIELD, null, 0f, 360f,
            Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), emptyList(), false, false,
        )

        private val described =
            SceneDescription(SceneKind.LISTENING, "rooms/atrium_6x4.yaml", 6f, 4f, 20f, 50f, listener, listOf(calm, air, rumble), emptyList(), emptyList())

        val file = SceneFile("recipe-calm-2-spread", "scenes/recipe-calm-2-spread.yaml", "recipe: Calm 2, spread", SceneKind.LISTENING, false, emptyList())

        /** The telemetry of the three sounds, each at its place with no gain (an ambient sound has none). */
        fun telemetry(pad: SourceSignal, air: SourceSignal, rumble: SourceSignal) = Telemetry(
            sources = listOf(
                SourceTelemetry("pad", 0u, soundAt, 0f, false, Position(1f, 0f, 0f), pad, 0u, 0f, 0f),
                SourceTelemetry("air", 1u, soundAt, 0f, false, Position(1f, 0f, 0f), air, 0u, 0f, 0f),
                SourceTelemetry("rumble", 2u, soundAt, 0f, false, Position(1f, 0f, 0f), rumble, 0u, 0f, 0f),
            ),
            peaksDb = listOf(-20f, -20f),
            output = Output(RenderMode.HRTF, ChannelMode.STEREO),
            channelsInUse = emptyList(),
            volume = 1f,
            listenerFacing = Position(0f, 1f, 0f),
            headTracking = HeadTrackingStatus.OFF,
        )

        /** Sampled pixels (every fourth row and column) in a layer's hue that count as it being seen. */
        const val SeenPixels = 200

        /** A moment of the render: its telemetry, the layers that sound then and those that are silent. */
        class Moment(val name: String, val telemetry: Telemetry, val seen: List<String>, val unseen: List<String> = emptyList())

        /**
         * Moments of the render (`render` of the spread scene, seed 1, telemetry every 0.1 s):
         * relative RMS, low and high share, and each layer's RMS (chords, colour, pings, swoosh).
         */
        val moments = listOf(
            // 51.0 s: the chords alone, p = 0.9993, 0.0003, 0.0002, 0.0001.
            Moment(
                "chord-alone",
                telemetry(
                    SourceSignal(1.5823f, .8647f, .0038f, listOf(1.5818f, .02742f, .02487f, .01718f)),
                    SourceSignal(1.0916f, .6753f, .1736f, listOf(1.0916f)),
                    SourceSignal(.9815f, .9634f, .001f, listOf(.9815f)),
                ),
                listOf("chords"),
            ),
            // 39.5 s: a ping struck, p = 0.5376, 0.0923, 0.3701, 0.
            Moment(
                "ping-strike",
                telemetry(
                    SourceSignal(1.0202f, .6522f, .016f, listOf(.74797f, .30994f, .62066f, 0f)),
                    SourceSignal(1.0519f, .6424f, .1857f, listOf(1.0519f)),
                    SourceSignal(1.3219f, .9723f, .0007f, listOf(1.3219f)),
                ),
                listOf("chords", "colour", "pings"),
                listOf("swoosh"),
            ),
            // 40.6 s: the ping's tail, p = 0.9382, 0.0341, 0.0277, 0.
            Moment(
                "ping-tail",
                telemetry(
                    SourceSignal(1.2961f, .8647f, .0041f, listOf(1.25538f, .2393f, .21586f, 0f)),
                    SourceSignal(1.0072f, .6044f, .2023f, listOf(1.0072f)),
                    SourceSignal(1.2321f, .9701f, .0008f, listOf(1.2321f)),
                ),
                listOf("chords", "colour", "pings"),
                listOf("swoosh"),
            ),
            // 30.5 s: the swoosh at its peak, p = 0.9032, 0.0914, 0.0015, 0.0038.
            Moment(
                "swoosh-peak",
                telemetry(
                    SourceSignal(.8254f, .7447f, .0107f, listOf(.78445f, .24956f, .0324f, .05101f)),
                    SourceSignal(1.2017f, .7334f, .1375f, listOf(1.2017f)),
                    SourceSignal(1.1853f, .9762f, .0006f, listOf(1.1853f)),
                ),
                listOf("chords", "colour", "swoosh"),
            ),
            // 33.2 s: the colour at its peak, p = 0.7893, 0.2103, 0.0003, 0.0001.
            Moment(
                "colour-peak",
                telemetry(
                    SourceSignal(.8195f, .7769f, .008f, listOf(.72804f, .37585f, .01386f, .00724f)),
                    SourceSignal(.9958f, .5894f, .2146f, listOf(.9958f)),
                    SourceSignal(1.1816f, .9654f, .0009f, listOf(1.1816f)),
                ),
                listOf("chords", "colour"),
            ),
        )

        @Composable
        fun Paper(appearance: Appearance, content: @Composable () -> Unit) {
            AtriumTheme(appearance) { Box(Modifier.fillMaxSize().background(AtriumTokens.current.surface)) { content() } }
        }

        /**
         * The ink of [frames], one telemetry a frame at thirty frames a second, as [InkField] draws it in a
         * window 1000 × 750 dp at twice the pixels: its waters sized and stepped as it does them, drawn
         * once at the end (drawing every frame on the CPU would take minutes a picture).
         */
        fun inkPicture(appearance: Appearance, style: InkStyle, frames: List<Telemetry>): Image {
            val width = 2000
            val height = 1500
            val longSideDp = 1000f
            val listenerX = width / 2f
            val listenerY = height * .42f
            val reach = max(width, height) * .72f
            val waters = style.layers.map { layer ->
                val cell = InkFluid.cellSize(width.toFloat(), height.toFloat(), layer.cellsAcross)
                val fluid = InkFluid(
                    columns = ceil(width / cell).toInt(),
                    rows = ceil(height / cell).toInt(),
                    listenerX = listenerX / cell,
                    listenerY = listenerY / cell,
                    reach = reach / cell,
                    detail = layer.dyeDetail(longSideDp, layer.cellsAcross),
                    layer = layer,
                )
                Triple(layer, cell, fluid)
            }
            for (telemetry in frames) {
                val plumes = inksFor(file, described, telemetry).flatMap { it.plumes }
                for ((layer, _, fluid) in waters) fluid.step(plumes.map { it.forBand(layer.band) }, FrameSeconds * layer.speed)
            }
            val seconds = frames.size * FrameSeconds
            return ImageComposeScene(width, height, Density(2f)) {
                Paper(appearance) {
                    val ring = AtriumTokens.current.listenerRing
                    Canvas(Modifier.fillMaxSize()) {
                        for ((layer, cell, fluid) in waters) {
                            drawInk(fluid, ByteArray(fluid.dyeColumns * fluid.dyeRows * 4), cell, seconds * layer.speed, null, layer.opacity, finish = style.finish)
                        }
                        // The listener's rings, as InkField draws them.
                        for (index in 0 until 5) {
                            drawCircle(ring, density * (40f + 14f * index), Offset(listenerX, listenerY), style = Stroke(width = density * .7f))
                        }
                    }
                }
            }.closing { it.render() }
        }

        /** The 3D map at [telemetry], 700 × 600 dp. */
        fun mapPicture(appearance: Appearance, telemetry: Telemetry): Image {
            val inks = inksFor(file, described, telemetry)
            return ImageComposeScene(700 * 2, 600 * 2, Density(2f)) { Paper(appearance) { SceneMap(telemetry, inks, Modifier.fillMaxSize()) } }
                .closing { it.render() }
        }

        fun save(image: Image, name: String) {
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
}
