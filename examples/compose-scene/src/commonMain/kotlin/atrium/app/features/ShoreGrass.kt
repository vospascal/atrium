package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.random.Random

/**
 * A grassy bank down to the water: a soft green band along the shore and tufts of short strokes on
 * it, most leaning away from the water and some hanging over it, as a mown bank's edge does.
 */
internal fun shoreGrass(spots: List<ShoreSpot>, closed: Boolean, random: Random): ShoreDrawing {
    val tufts = ArrayList<Blade>()
    var ahead = 0f
    for (spot in spots) {
        ahead -= ShoreStep
        if (ahead > 0f) continue
        ahead = TuftStep * (.6f + .8f * random.nextFloat())
        val base = spot.at + spot.outward * (-.03f + .8f * random.nextFloat() * random.nextFloat())
        val facing = kotlin.math.atan2(spot.outward.y, spot.outward.x)
        repeat(3 + random.nextInt(3)) {
            // Mostly outward; a quarter of the blades lean back over the water.
            val back = random.nextFloat() < .25f
            val angle = facing + (random.nextFloat() - .5f) * 1.6f + if (back) kotlin.math.PI.toFloat() else 0f
            tufts += Blade(base, angle, BladeLength * (.5f + random.nextFloat()), random.nextInt(4))
        }
    }
    val wobble = Wobble(random)
    return ShoreGrass(ribbon(spots, closed, -.04f, 1.1f, wobble), ribbon(spots, closed, -.04f, .55f, wobble), tufts)
}

private class Blade(val base: Offset, val angle: Float, val length: Float, val colour: Int)

private class ShoreGrass(private val bank: List<Offset>, private val nearBank: List<Offset>, private val blades: List<Blade>) : ShoreDrawing {
    override fun DrawScope.onShore(look: FeatureLook) {
        val greens = look.palette.bush
        val bankPath = pathThrough(bank.map(look::screen), closed = true)
        drawPath(bankPath, greens[2].copy(alpha = .32f))
        drawPigment(bankPath, greens[1], .25f, look)
        drawPath(pathThrough(nearBank.map(look::screen), closed = true), greens[1].copy(alpha = .26f))
        val width = max(look.density * .9f, look.pixels(.02f))
        for (blade in blades) {
            val from = look.screen(blade.base)
            val long = look.pixels(blade.length)
            // On screen y runs down, so a northward blade is drawn upward.
            val to = Offset(from.x + cos(blade.angle) * long, from.y - sin(blade.angle) * long)
            drawLine(greens[min(blade.colour, greens.size - 1)].copy(alpha = .8f), from, to, strokeWidth = width, cap = StrokeCap.Round)
        }
    }
}

/** Metres between tufts, and a blade's length. */
private const val TuftStep = .08f
private const val BladeLength = .22f
