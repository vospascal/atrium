package atrium.app.player

import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import atrium.app.ui.node
import kotlin.math.roundToInt
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import atrium.engine.HeadTrackingStatus
import atrium.engine.RenderMode
import atrium.engine.Telemetry
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.sin
import atrium.app.ink.LocalInkTint
import atrium.app.ink.Plume
import atrium.app.ink.SoundInk
import androidx.compose.ui.graphics.Color
import atrium.app.Point
import atrium.app.bearingLabel

/** What a [Pin] stands for, which decides how it is drawn. */
internal enum class PinKind {
    /** A sound drawn as one plume: a pin, its name and a halo as strong as it, faint when silent. */
    Sound,

    /** A sound drawn layer by layer: its pin and name, its layers' halos in place of its own. */
    Layered,

    /** A layer placed apart: a small pin and name at its place, joined to its sound's pin. */
    PlacedLayer,

    /** A layer without a place: only a halo, at its sound's pin. */
    LayerHalo,
}

/**
 * A pin on the map, relative to the listener (m); a placed layer's is joined to its sound's pin at
 * [joinedTo], and [of] is that sound's name.
 */
internal data class Pin(
    val name: String,
    val offset: Point,
    val plume: Plume,
    val kind: PinKind = PinKind.Sound,
    val joinedTo: Point? = null,
    val of: String? = null,
)

/**
 * The pins for [inks], each in its plume's colour or in [tint]. A sound drawn layer by layer
 * keeps its pin and name with no halo of its own: each layer without a place is a halo at it, in
 * the layer's colour and as strong as the layer, and each placed layer a small pin at its place,
 * joined to its sound's.
 */
internal fun pinsFor(inks: List<SoundInk>, tint: Color?): List<Pin> = inks.flatMap { sound ->
    fun inked(plume: Plume) = if (tint == null) plume else plume.copy(color = tint)
    if (sound.layers.isEmpty()) return@flatMap listOf(Pin(sound.name, sound.offset, inked(sound.plume)))
    listOf(Pin(sound.name, sound.offset, inked(sound.plume), PinKind.Layered)) + sound.layers.map { layer ->
        if (layer.placed) {
            Pin(layer.name, layer.offset, inked(layer.plume), PinKind.PlacedLayer, joinedTo = sound.offset, of = sound.name)
        } else {
            Pin(layer.name, sound.offset, inked(layer.plume), PinKind.LayerHalo)
        }
    }
}

/**
 * What the map says as nodes, so a screen reader or an agent finds what it draws: each pin it draws
 * (a layer's halo is not one) by name, a placed layer as "pings of Calm 2", and the listener, each
 * with where it stands (m from the listener, raised to its height as it is drawn). As the editor's
 * map does; these take no action, since the player's map selects nothing.
 */
internal fun pinNodes(pins: List<Pin>): List<Pair<String, Point>> =
    pins.filter { it.kind != PinKind.LayerHalo }.map { pin ->
        val name = pin.of?.let { "${pin.name} of $it" } ?: pin.name
        name to Point(pin.offset.x, pin.offset.y, max(0f, pin.offset.z))
    } + ("Listener" to Point(0f, 0f, 0f))

/** The size of the node over each pin (dp): the least a pointer or a finger is asked to hit. */
private val PinNodeSize = 28.dp

/** How far the listener's facing wedge reaches (dp), and how wide it opens to each side. */
private const val FacingReach = 56f
private const val FacingSpread = (35.0 * PI / 180.0).toFloat()
private const val FacingSteps = 12

/**
 * The scene from above at an angle, centred on the listener: every sound as
 * a pin in its ink color, raised to its height, with a halo as strong as its
 * plume, or, for a sound drawn layer by layer, a halo for each of its layers
 * ([pinsFor]). Positions are live while the scene plays.
 *
 * The wedge at the centre is where the listener faces, as the engine reports
 * it. It turns with the head, and darkens, while a head tracker is sending.
 */
@Composable
internal fun SceneMap(
    telemetry: Telemetry?,
    inks: List<SoundInk>,
    modifier: Modifier = Modifier,
) {
    val colors = AtriumTokens.current
    val tint = LocalInkTint.current
    val text = rememberTextMeasurer()
    val pins = pinsFor(inks, tint)
    val half = mapHalfSide(pins)
    var drawn by remember { mutableStateOf(Size.Zero) }

    Box(modifier.onSizeChanged { drawn = Size(it.width.toFloat(), it.height.toFloat()) }) {
    Canvas(Modifier.matchParentSize()) {
        val projection = Projection(size, half * 2, half * 2)
        fun at(x: Float, y: Float, z: Float = 0f) = projection.project(Point(x + half, y + half, z))

        val step = gridStep(half)
        var line = -half - (-half).mod(step)
        while (line <= half) {
            drawLine(colors.rail, at(line, -half), at(line, half), strokeWidth = density * .7f)
            drawLine(colors.rail, at(-half, line), at(half, line), strokeWidth = density * .7f)
            line += step
        }

        val listener = at(0f, 0f)
        for (ring in 1..3) {
            drawCircle(colors.listenerRing, density * 5f * ring, listener, style = Stroke(width = density * .7f))
        }

        telemetry?.let { live ->
            // The same size on screen for a small scene and a large one.
            val reach = density * FacingReach / projection.pixelsPerMetre
            val heading = atan2(live.listenerFacing.y, live.listenerFacing.x)
            val wedge = Path().apply {
                moveTo(listener.x, listener.y)
                for (step in 0..FacingSteps) {
                    val angle = heading - FacingSpread + 2 * FacingSpread * step / FacingSteps
                    val edge = at(cos(angle) * reach, sin(angle) * reach)
                    lineTo(edge.x, edge.y)
                }
                close()
            }
            val tracked = live.headTracking == HeadTrackingStatus.RECEIVING
            drawPath(wedge, colors.text.copy(alpha = if (tracked) .24f else .12f))
            drawLine(
                colors.text.copy(alpha = if (tracked) .9f else .45f),
                listener,
                at(cos(heading) * reach, sin(heading) * reach),
                strokeWidth = density * 1.4f,
            )
            headTrackingNote(live)?.let { note ->
                val label = text.measure(note, TextStyle(color = colors.textMuted, fontSize = AtriumType.Label))
                // Along the bottom edge, clear of the pins and their names.
                drawText(
                    label,
                    topLeft = Offset((size.width - label.size.width) / 2f, size.height - label.size.height - density * 6f),
                )
            }
        }

        // The lines that join placed layers to their sounds, under every pin and name.
        pins.forEach { pin ->
            val sound = pin.joinedTo ?: return@forEach
            drawLine(
                pin.plume.color.copy(alpha = .55f),
                at(sound.x, sound.y, max(0f, sound.z)),
                at(pin.offset.x, pin.offset.y, max(0f, pin.offset.z)),
                strokeWidth = density * 1f,
            )
        }
        // Back to front; halos before the pin they gather at, so the pin and its name stay on top.
        pins.sortedWith(compareByDescending<Pin> { it.offset.x + it.offset.y }.thenBy { if (it.kind == PinKind.LayerHalo) 0 else 1 })
            .forEach { pin ->
                val ground = at(pin.offset.x, pin.offset.y)
                val height = at(pin.offset.x, pin.offset.y, max(0f, pin.offset.z))
                val small = pin.kind == PinKind.PlacedLayer
                val strength = if (pin.kind == PinKind.Layered) 0f else pin.plume.strength
                val halo = density * (if (small) 12f + 22f * strength else 18f + 30f * strength)
                // A sound's halo stays faint while it is silent; a layer's goes with its level.
                val floor = if (pin.kind == PinKind.Sound) .1f else 0f
                if (strength > 0f || floor > 0f) {
                    drawCircle(
                        Brush.radialGradient(
                            0f to pin.plume.color.copy(alpha = .45f * strength + floor),
                            1f to pin.plume.color.copy(alpha = 0f),
                            center = ground,
                            radius = halo,
                        ),
                        halo,
                        ground,
                    )
                }
                if (pin.kind == PinKind.LayerHalo) return@forEach
                if (height != ground) drawLine(pin.plume.color, ground, height, strokeWidth = density * 1.2f)
                drawCircle(pin.plume.color, density * (if (small) 3.5f else 5f), height)
                val label = text.measure(pin.name, TextStyle(color = if (small) colors.textMuted else colors.text, fontSize = if (small) AtriumType.Annotation else AtriumType.Caption))
                // A placed layer's name on the side away from its sound, so the two names do not meet.
                val sound = pin.joinedTo?.let { at(it.x, it.y, max(0f, it.z)) }
                val leftward = sound != null && height.x < sound.x - density * 3f
                val gap = density * (if (small) 7f else 9f)
                drawText(label, topLeft = Offset(if (leftward) height.x - gap - label.size.width else height.x + gap, height.y - label.size.height / 2f))
            }
    }
    if (drawn != Size.Zero) {
        val projection = Projection(drawn, half * 2, half * 2)
        val nodeHalf = with(LocalDensity.current) { PinNodeSize.toPx() / 2f }
        pinNodes(pins).forEachIndexed { index, (name, point) ->
            val at = projection.project(Point(point.x + half, point.y + half, point.z))
            Box(
                Modifier.offset { IntOffset((at.x - nodeHalf).roundToInt(), (at.y - nodeHalf).roundToInt()) }
                    .size(PinNodeSize)
                    .node(id = "player.pin.$index", name = name, kind = "pin"),
            )
        }
    }
    }
}

/**
 * What the map says about head tracking, or null when there is nothing to say:
 * speakers do not follow a head, so the hint to switch it on is for headphones only.
 */
internal fun headTrackingNote(live: Telemetry): String? = when (live.headTracking) {
    HeadTrackingStatus.RECEIVING -> "Head tracking · facing ${bearingLabel(live.listenerFacing)}"
    HeadTrackingStatus.WAITING -> "Head tracking · waiting for head movement"
    HeadTrackingStatus.OFF ->
        if (live.output.renderMode == RenderMode.HRTF) "Head tracking is off · switch it on in Settings" else null
}

/**
 * Half the side of the square the map shows (m): room around the farthest pin, a third of its
 * distance and a metre more, and at least 3 m. A room-sized scene fills the map, so a layer
 * placed 2 m from its sound is seen apart from it (with a fixed 4 m margin, a 6 × 4 m room took
 * up a fifth of the map's width).
 */
internal fun mapHalfSide(pins: List<Pin>): Float {
    val farthest = pins.maxOfOrNull { max(abs(it.offset.x), abs(it.offset.y)) } ?: 10f
    return max(3f, farthest * 1.3f + 1f)
}

/** A grid line every 1, 5, 10 or 20 m, so a map shows about ten of them. */
private fun gridStep(half: Float) = when {
    half <= 6f -> 1f
    half <= 25f -> 5f
    half <= 50f -> 10f
    else -> 20f
}

/** An isometric-style view of a width × depth ground area, fitted to [size]. */
internal class Projection(size: Size, width: Float, depth: Float) {
    private val diagonals = (width + depth) * Diagonal
    val pixelsPerMetre = (minOf(size.width * .84f, size.height * 1.36f) / diagonals).coerceAtLeast(.01f)
    private val unit = pixelsPerMetre * Diagonal
    private val origin = Offset(
        size.width / 2 - (width - depth) / 2 * unit,
        size.height * .48f - (width + depth) / 2 * unit * Tilt,
    )

    fun project(point: Point) = origin + Offset(
        (point.x - point.y) * unit,
        (point.x + point.y) * unit * Tilt - point.z * pixelsPerMetre,
    )

    companion object {
        private const val Diagonal = .70710677f
        const val Tilt = .52f
    }
}
