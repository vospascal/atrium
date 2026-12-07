package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.lerp
import kotlin.random.Random

/** The colour at [tone] (0 first stop to 1 last) on a ramp of stops, blended between the two it lies between. */
internal fun List<Color>.ramp(tone: Float): Color {
    val position = tone.coerceIn(0f, 1f) * (size - 1)
    val low = position.toInt().coerceAtMost(size - 2)
    return lerp(this[low], this[low + 1], position - low)
}

/**
 * Lay [look]'s pigment over [path] in [ink] at [strength]: blotches and granulation in the shape's own
 * colour, so a flat wash dries unevenly as a real one does. Nothing where no pigment is painted.
 */
internal fun DrawScope.drawPigment(path: androidx.compose.ui.graphics.Path, ink: Color, strength: Float, look: FeatureLook) {
    val pigment = look.pigment ?: return
    drawPath(path, pigment, alpha = strength, colorFilter = androidx.compose.ui.graphics.ColorFilter.tint(ink, androidx.compose.ui.graphics.BlendMode.SrcIn))
}

/** A random stream for one part of one feature: the same seed and part give the same numbers on every run and every platform. */
internal fun featureRandom(seed: ULong, part: Int): Random = Random(seed.toLong() * 31L + part)

/**
 * A wash of [ink] filling [outline] (metres) at [strength], with its edge feathered: the same shape
 * stroked [feather] metres wide and again half that, each at 40 % of the strength, so the colour
 * thins out past its outline instead of stopping at it.
 */
internal fun DrawScope.drawWash(outline: List<Offset>, ink: Color, strength: Float, feather: Float, look: FeatureLook) {
    val path = pathThrough(outline.map(look::screen), closed = true)
    drawPath(path, ink.copy(alpha = strength))
    val edge = ink.copy(alpha = strength * .4f)
    drawPath(path, edge, style = Stroke(width = look.pixels(feather), cap = StrokeCap.Round, join = StrokeJoin.Round))
    drawPath(path, edge, style = Stroke(width = look.pixels(feather / 2f), cap = StrokeCap.Round, join = StrokeJoin.Round))
}
