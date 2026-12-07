package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.hypot
import kotlin.random.Random

/**
 * A dry stone wall: pale stones laid along the line in two staggered faces with the coping on top,
 * each stone the same worn pebble the pond's shore is set with, only smaller, so a wall reads as
 * built from the same ground.
 */
internal fun fenceWall(runs: List<List<Offset>>, random: Random): FenceStyleDrawing {
    val stones = runs.flatMap { run ->
        val spots = alongLine(run, StoneStep)
        spots.mapIndexed { index, at ->
            val next = spots.getOrElse(index + 1) { spots.getOrElse(index - 1) { at + Offset(1f, 0f) } }
            val way = if (index + 1 < spots.size) next - at else at - next
            val length = hypot(way.x, way.y).coerceAtLeast(.001f)
            val across = Offset(-way.y / length, way.x / length)
            val face = if (index % 2 == 0) 1f else -1f
            listOf(
                stoneAt(at + across * (face * WallWidth * .25f), StoneRadius * (.8f + .5f * random.nextFloat()), random, faceted = false),
                stoneAt(at + across * ((random.nextFloat() - .5f) * WallWidth * .2f), StoneRadius * (.7f + .4f * random.nextFloat()), random, faceted = false),
            )
        }.flatten()
    }.sortedByDescending { it.centre.y }
    return Wall(stones)
}

private class Wall(private val stones: List<Stone>) : FenceStyleDrawing {
    override fun DrawScope.drawShadow(look: FeatureLook) {
        for (stone in stones) drawStoneShadow(stone, look, length = 2.2f)
    }

    override fun DrawScope.draw(look: FeatureLook) {
        for (stone in stones) drawStone(stone, look, underWater = 0f)
    }
}

/** Metres between stones along the wall, a stone's radius, and the wall's width across. */
private const val StoneStep = .4f
private const val StoneRadius = .3f
private const val WallWidth = .9f
