package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/**
 * A wildflower meadow: long grass crowded edge to edge in greens and ripe ochres, pale seed heads
 * nodding over it, and flowers all through it: ox-eye white, buttercup, clover pink, and violet
 * spikes standing above the rest.
 */
internal fun coverMeadow(outline: List<Offset>, random: Random): CoverDrawing {
    val area = polygonArea(outline)
    val ground = groundTexture(outline, TextureStyle(strandsPerSquareMetre = 20f, strandLength = .5f, strandWidth = .03f, strandAlpha = .85f, spread = 1.4f), random)
    val seeds = scatterIn(outline, (area * SeedsPerSquareMetre).toInt(), random).map {
        Strand(it, (-PI / 2.0).toFloat() + (random.nextFloat() - .5f) * 1.2f, .12f, 0)
    }
    val flowers = scatterIn(outline, (area * FlowersPerSquareMetre).toInt(), random).map { it to random.nextInt(4) }
    val spikes = scatterIn(outline, (area * SpikesPerSquareMetre).toInt(), random).map {
        Strand(it, (-PI / 2.0).toFloat() + (random.nextFloat() - .5f) * .5f, .3f, 0)
    }
    fun <T> grid(items: List<T>, at: (T) -> Offset) = CellGrid(items, at, List(items.size) { random.nextFloat() })
    return Meadow(ground, grid(seeds) { it.root }, grid(flowers) { it.first }, grid(spikes) { it.root })
}

private class Meadow(
    private val ground: GroundTexture,
    private val seeds: CellGrid<Strand>,
    private val flowers: CellGrid<Pair<Offset, Int>>,
    private val spikes: CellGrid<Strand>,
) : CoverDrawing {
    override fun DrawScope.draw(look: FeatureLook) {
        val palette = look.palette
        with(ground) { draw(look, palette.meadow) }
        val seedWidth = markWidth(look, .035f)
        seeds.forEachVisible(this, look, .2f) { drawStrand(it, palette.meadow[6].copy(alpha = .8f), seedWidth, look) }
        val spikeWidth = markWidth(look, .05f)
        spikes.forEachVisible(this, look, .4f) { drawStrand(it, palette.flower[2], spikeWidth, look) }
        val radius = maxOf(look.pixels(FlowerRadius), look.density * 1.1f)
        val colours = listOf(palette.flower[0], palette.flower[1], palette.meadow[7], palette.flower[0])
        flowers.forEachVisible(this, look, .2f) { (at, colour) ->
            val middle = look.screen(at)
            drawCircle(colours[colour], radius, middle)
            // An ox-eye's yellow eye; the others are small enough to be one dot.
            if (colour == 0 && radius > look.density * 2f) drawCircle(palette.flower[1], radius * .4f, middle)
        }
    }
}

/** [strand] as one line of [colour], [width] pixels wide. */
internal fun DrawScope.drawStrand(strand: Strand, colour: androidx.compose.ui.graphics.Color, width: Float, look: FeatureLook) {
    val from = look.screen(strand.root)
    val long = maxOf(look.pixels(strand.length), look.density * 1.5f)
    drawLine(colour, from, Offset(from.x + cos(strand.angle) * long, from.y + sin(strand.angle) * long), strokeWidth = width, cap = StrokeCap.Round)
}

private const val SeedsPerSquareMetre = 1.2f
private const val FlowersPerSquareMetre = 1.6f
private const val FlowerRadius = .08f
private const val SpikesPerSquareMetre = .3f
