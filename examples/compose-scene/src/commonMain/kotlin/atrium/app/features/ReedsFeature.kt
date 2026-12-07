package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import atrium.engine.FeatureDescription
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

/**
 * Reeds: many short thin strokes in green and ochre scattered inside the outline, all leaning one
 * way with some variation, over a faint green wash, and bending a little with the wind.
 */
internal fun reedsShape(feature: FeatureDescription): FeatureShape {
    val outline = feature.points.map { Offset(it.x, it.y) }
    val random = featureRandom(feature.seed, ReedsPart)
    val count = (polygonArea(outline) * StrokesPerSquareMetre).toInt().coerceIn(MostFew, MostStrokes)
    val strokes = scatterIn(outline, count, random).map { base ->
        val lean = (-PI / 2.0 + (random.nextFloat() - .5f) * 1.0).toFloat()
        Reed(base, lean, ReedLength * (.5f + random.nextFloat()), random.nextInt(ReedColours), random.nextFloat() * (2.0 * PI).toFloat())
    }
    return Reeds(softOutline(outline, featureRandom(feature.seed, ReedsWashPart)), strokes)
}

private class Reed(val base: Offset, val lean: Float, val length: Float, val colour: Int, val phase: Float)

private class Reeds(private val wash: List<Offset>, private val strokes: List<Reed>) : FeatureShape {
    override val bounds = boundsOf(wash)
    override val order = Stacking.Reeds
    override val flat = true

    override fun DrawScope.draw(look: FeatureLook) {
        val colours = look.palette.reeds
        drawWash(wash, colours[0], .20f, .8f, look)
        val width = look.density * 1f
        for (reed in strokes) {
            val from = look.screen(reed.base)
            val long = max(look.pixels(reed.length), look.density * 3f)
            var tipX = cos(reed.lean) * long
            var tipY = sin(reed.lean) * long
            if (look.sway > 0f) {
                // The tip bends along the wind, the base stays.
                val bend = look.sway * long * .25f * sin(look.clock * 1.7f + reed.phase)
                tipX += look.windDirection.x * bend
                tipY += look.windDirection.y * bend
            }
            drawLine(colours[min(reed.colour, colours.size - 1)].copy(alpha = .85f), from, Offset(from.x + tipX, from.y + tipY), strokeWidth = width, cap = StrokeCap.Round)
        }
    }
}

private const val ReedsPart = 41
private const val ReedsWashPart = 42
private const val StrokesPerSquareMetre = 9f
private const val MostFew = 40
private const val MostStrokes = 700
private const val ReedLength = .55f
private const val ReedColours = 4
