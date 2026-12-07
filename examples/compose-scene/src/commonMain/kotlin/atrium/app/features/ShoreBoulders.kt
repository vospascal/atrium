package atrium.app.features

import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.random.Random

/**
 * Boulders along the shore, half in the water: each the next one's distance on from the last by
 * their sizes, so big and small sit shoulder to shoulder, mostly middling and now and then a big one,
 * with a rare gap where plants would grow. [scale] shrinks them all along a narrow brook.
 */
internal fun shoreBoulders(spots: List<ShoreSpot>, scale: Float, random: Random): ShoreDrawing {
    val stones = ArrayList<Stone>()
    var ahead = 0f
    var last = 0f
    for (spot in spots) {
        ahead -= ShoreStep
        if (ahead > 0f) continue
        // The cube of a uniform number leans small.
        val pick = random.nextFloat()
        val radius = scale * (.18f + .62f * pick * pick * pick + .12f * random.nextFloat())
        val gap = if (random.nextFloat() < GapChance) .4f + .5f * random.nextFloat() else 0f
        ahead = (last + radius) * .8f + gap
        last = radius
        if (gap > 0f) continue
        stones += stoneAt(spot.at + spot.outward * ((random.nextFloat() - .3f) * radius * .8f), radius, random)
    }
    return ShoreBoulders(stones)
}

private class ShoreBoulders(private val stones: List<Stone>) : ShoreDrawing {
    override fun DrawScope.onShore(look: FeatureLook) {
        for (stone in stones) drawStoneShadow(stone, look)
        for (stone in stones) drawStone(stone, look, underWater = 0f)
    }
}

private const val GapChance = .05f
