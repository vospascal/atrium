package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.random.Random

/**
 * Reeds in the shallows: clumps standing just inside the water, each seen from above as a burst of
 * thin stems from a dark base, in greens and ochres, the tips bending with the wind. [scale] shrinks
 * them along a narrow brook.
 */
internal fun shoreReeds(spots: List<ShoreSpot>, scale: Float, random: Random): ShoreDrawing {
    val clumps = ArrayList<ReedClump>()
    var ahead = 0f
    for (spot in spots) {
        ahead -= ShoreStep
        if (ahead > 0f) continue
        ahead = ClumpStep * (.5f + random.nextFloat())
        val centre = spot.at - spot.outward * scale * (.05f + .45f * random.nextFloat())
        val size = scale * (.4f + .45f * random.nextFloat())
        val stems = List(16 + random.nextInt(12)) {
            Stem(random.nextFloat() * (2.0 * PI).toFloat(), size * (.45f + .55f * random.nextFloat()), random.nextInt(4))
        }
        clumps += ReedClump(centre, size, stems, random.nextFloat() * (2.0 * PI).toFloat())
    }
    return ShoreReeds(clumps)
}

private class Stem(val angle: Float, val length: Float, val colour: Int)

private class ReedClump(val centre: Offset, val size: Float, val stems: List<Stem>, val phase: Float)

private class ShoreReeds(private val clumps: List<ReedClump>) : ShoreDrawing {
    override fun DrawScope.onShore(look: FeatureLook) {
        val palette = look.palette
        val width = max(look.density * .8f, look.pixels(.015f))
        for (clump in clumps) {
            val from = look.screen(clump.centre)
            drawCircle(palette.reeds[0].copy(alpha = .30f), radius = look.pixels(clump.size * .7f), center = from)
            drawCircle(palette.water[3].copy(alpha = .30f), radius = look.pixels(clump.size * .25f), center = from)
            val bend = if (look.sway > 0f) look.sway * .25f * sin(look.clock * 1.7f + clump.phase) else 0f
            for (stem in clump.stems) {
                val long = look.pixels(stem.length)
                val to = Offset(
                    from.x + cos(stem.angle) * long + look.windDirection.x * bend * long,
                    from.y - sin(stem.angle) * long + look.windDirection.y * bend * long,
                )
                drawLine(palette.reeds[min(stem.colour, palette.reeds.size - 1)].copy(alpha = .85f), from, to, strokeWidth = width, cap = StrokeCap.Round)
            }
        }
    }
}

/** Metres between the clumps along the shore. */
private const val ClumpStep = .32f
