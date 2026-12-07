package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/**
 * Heath: the rough sandy grass, with heather in long drifts across it, each a mauve haze crowded with
 * pink and purple flowers over its woody brown, ragged at its ends, as heather grows in patches
 * where the sand is poorest and not as an even carpet.
 */
internal fun coverHeath(outline: List<Offset>, random: Random): CoverDrawing {
    val ground = roughGround(outline, random)
    val area = polygonArea(outline)
    val haze = ArrayList<Blot>()
    val flowers = ArrayList<Pair<Offset, Int>>()
    for (middle in scatterIn(outline, (area / AreaPerDrift).toInt().coerceAtLeast(1), random)) {
        val turn = random.nextFloat() * kotlin.math.PI.toFloat()
        val along = Offset(cos(turn), sin(turn))
        val across = Offset(-along.y, along.x)
        val length = DriftLength * (.6f + .8f * random.nextFloat())
        val width = DriftWidth * (.6f + .8f * random.nextFloat())
        // A drift is a few clumps strung along its length, each its own oval of flowers.
        repeat(5 + random.nextInt(5)) {
            val centre = middle + along * ((random.nextFloat() - .5f) * length) + across * ((random.nextFloat() - .5f) * width * .6f)
            val radius = width * (.2f + .3f * random.nextFloat())
            haze += Blot(centre, radius * 1.3f, 0)
            repeat((radius * radius * FlowersPerSquareMetre * 3f).toInt()) {
                val angle = random.nextFloat() * 6.283f
                val distance = radius * kotlin.math.sqrt(random.nextFloat())
                flowers += (centre + Offset(cos(angle) * distance * 1.4f, sin(angle) * distance * .8f).let { Offset(it.x * along.x - it.y * along.y, it.x * along.y + it.y * along.x) }) to random.nextInt(5)
            }
        }
    }
    return Heath(
        ground,
        CellGrid(haze, { it.at }, List(haze.size) { -1f }),
        CellGrid(flowers, { it.first }, List(flowers.size) { random.nextFloat() }),
    )
}

private class Heath(private val ground: RoughGround, private val haze: CellGrid<Blot>, private val flowers: CellGrid<Pair<Offset, Int>>) : CoverDrawing {
    override fun DrawScope.draw(look: FeatureLook) {
        with(ground) { draw(look) }
        val palette = look.palette
        // Zoomed out fewer flowers are drawn, so the haze carries the drift's colour in their place.
        val hazeStrength = .3f + .45f * (1f - keptShare(look))
        haze.forEachVisible(this, look, DriftWidth) { drawBlot(it, palette.heather[0], hazeStrength, look) }
        val dot = maxOf(look.pixels(FlowerRadius), look.density * .9f)
        // Mostly pink, some purple, a little of the woody brown between.
        val inks = listOf(palette.heather[1], palette.heather[0], palette.heather[1], palette.heather[2], palette.heather[3])
        flowers.forEachVisible(this, look, .2f) { (at, ink) -> drawCircle(inks[ink].copy(alpha = .85f), dot, look.screen(at)) }
    }
}

/** Square metres of heath to each drift, a drift's length and width (m). */
private const val AreaPerDrift = 260f
private const val DriftLength = 14f
private const val DriftWidth = 4.5f
/** Heather flowers in a clump (m²), and their radius (m). */
private const val FlowersPerSquareMetre = 30f
private const val FlowerRadius = .06f
