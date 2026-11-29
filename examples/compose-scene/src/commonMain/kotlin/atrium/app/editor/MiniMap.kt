package atrium.app.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import atrium.app.ui.AtriumSize
import atrium.app.ui.AtriumTokens
import atrium.app.ui.nodeMuted
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.ln
import kotlin.math.sin

/*
 * Where one sound lies around the listener, as a small disc on a mixer strip: the listener in the
 * middle facing up, the sound a dot where it is, so a turn of the head turns the dot the other
 * way, as it does on the editor's map (which keeps north up and turns the listener instead).
 */

/** Where a sound is drawn on the disc: [x] right and [y] down, each from -1 to 1 and no further than the rim. */
internal data class MiniMapDot(val x: Float, val y: Float)

/** The farthest distance the disc tells apart (m): a sound further than this is on the rim. */
internal const val MiniMapFarthest = 64f

/**
 * How far from the middle of the disc a sound [distance] metres away is drawn, 0 to 1. The distance
 * is compressed, as the ear hears it: each doubling of the distance moves the dot the same step
 * outward, from the middle at the listener's feet to the rim at [MiniMapFarthest].
 */
internal fun miniMapRadius(distance: Float): Float =
    (ln(1f + distance.coerceAtLeast(0f)) / ln(1f + MiniMapFarthest)).coerceIn(0f, 1f)

/**
 * Where a sound that is [east] and [north] metres from the listener is drawn when the listener
 * faces [heading] (radians, counter-clockwise from east, as the engine says it): straight ahead is
 * up, to the listener's right is to the right.
 */
internal fun miniMapDot(east: Float, north: Float, heading: Float): MiniMapDot {
    val radius = miniMapRadius(hypot(east, north))
    val relative = atan2(north, east) - heading
    return MiniMapDot(-sin(relative) * radius, -cos(relative) * radius)
}

/**
 * The disc for one sound, [east] and [north] metres from the listener who faces [heading]. A point
 * is a dot in [color]; an [ambient] sound is an arc along the rim, [arc] degrees wide and centred on
 * the side its place lies on, or the whole rim when it comes from all round. A [silenced] sound is faint.
 * It is described to a screen reader as [description].
 */
@Composable
internal fun MiniMap(
    east: Float,
    north: Float,
    heading: Float,
    ambient: Boolean,
    arc: Float,
    color: Color,
    silenced: Boolean,
    description: String,
    modifier: Modifier = Modifier,
) {
    val tokens = AtriumTokens.current
    Canvas(modifier.size(AtriumSize.MixerMap).semantics { contentDescription = description; nodeMuted = silenced }) {
        val middle = Offset(size.width / 2f, size.height / 2f)
        val rim = size.minDimension / 2f - 4.dp.toPx()
        val ring = Stroke(1.dp.toPx())
        // The rim, and the rings at 5 m and 20 m between it and the listener.
        drawCircle(tokens.listenerRing, rim, middle, style = ring)
        for (metres in listOf(5f, 20f)) drawCircle(tokens.listenerRing, rim * miniMapRadius(metres), middle, style = ring)
        // The way the listener faces: a tick over the top of the rim.
        drawLine(tokens.textMuted, Offset(middle.x, middle.y - rim - 3.dp.toPx()), Offset(middle.x, middle.y - rim + 3.dp.toPx()), 1.5.dp.toPx())
        val dot = miniMapDot(east, north, heading)
        val alpha = if (silenced) .35f else 1f
        if (ambient) {
            val whole = ambientHalfArc(arc) == null || hypot(east, north) < SurroundWithinMetre
            val bounds = Size(rim * 2, rim * 2)
            val corner = Offset(middle.x - rim, middle.y - rim)
            val centre = atan2(dot.y, dot.x) * 180f / PI.toFloat()
            val sweep = if (whole) 360f else arc.coerceAtLeast(NarrowestArc)
            val start = if (whole) 0f else centre - sweep / 2f
            drawArc(tokens.text.copy(alpha = .6f * alpha), start, sweep, false, corner, bounds, style = Stroke(7.dp.toPx()))
            drawArc(color.copy(alpha = alpha), start, sweep, false, corner, bounds, style = Stroke(4.5.dp.toPx()))
        } else {
            val at = Offset(middle.x + dot.x * rim, middle.y + dot.y * rim)
            drawCircle(tokens.text.copy(alpha = .7f * alpha), 5.5.dp.toPx(), at)
            drawCircle(color.copy(alpha = alpha), 4.dp.toPx(), at)
        }
        // The listener, facing up.
        val listener = Path().apply {
            moveTo(middle.x, middle.y - 5.dp.toPx())
            lineTo(middle.x + 3.5.dp.toPx(), middle.y + 3.5.dp.toPx())
            lineTo(middle.x - 3.5.dp.toPx(), middle.y + 3.5.dp.toPx())
            close()
        }
        drawPath(listener, tokens.text)
    }
}

/** An ambient sound this close to the listener comes from all round, as on the editor's map (m). */
private const val SurroundWithinMetre = 1f
