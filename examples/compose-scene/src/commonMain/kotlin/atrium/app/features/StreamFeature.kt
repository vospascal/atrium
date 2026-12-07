package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import atrium.engine.FeatureDescription
import kotlin.math.max
import kotlin.math.roundToInt

/**
 * A brook drawn as the pond is: teal water between two banks, its width wandering a little along the
 * course, deeper down the middle, pale streaks of current along it, a few stones showing through, and
 * each bank made of the stretches its `edge` says (boulders, grass, reeds, beach; `Shore.kt`).
 * Where a path crosses, a ford of flat stones. Zoomed out so far that the water would be a
 * hairline, it is a plain teal line a few pixels wide.
 */
internal fun streamShape(feature: FeatureDescription, paths: List<List<Offset>>): FeatureShape {
    val random = featureRandom(feature.seed, StreamPart)
    val course = alongLine(smoothThrough(feature.points.map { Offset(it.x, it.y) }, closed = false), ShoreStep)
    val wobble = Wobble(random)
    val half = feature.size / 2f
    // Left of the way the brook runs: its direction turned a quarter.
    val across = course.indices.map { index ->
        val along = course[(index + 1).coerceAtMost(course.size - 1)] - course[(index - 1).coerceAtLeast(0)]
        val length = max(along.getDistance(), 1e-4f)
        Offset(-along.y / length, along.x / length)
    }
    // The width wanders a little, and rounds off over the last metre and a half at each end, where
    // the brook rises or runs out.
    val reach = course.indices.map { index ->
        val fromEnd = (minOf(index, course.size - 1 - index) * ShoreStep / EndLength).coerceIn(0f, 1f)
        val rounded = kotlin.math.sqrt(1f - (1f - fromEnd) * (1f - fromEnd))
        half * (.8f + .2f * wobble.at(index)) * (.15f + .85f * rounded)
    }
    fun band(share: Float) = course.indices.map { course[it] + across[it] * (reach[it] * share) } +
        course.indices.reversed().map { course[it] - across[it] * (reach[it] * share) }
    val water = band(1f)
    val left = course.indices.map { ShoreSpot(course[it] + across[it] * reach[it], across[it]) }
    val right = course.indices.map { ShoreSpot(course[it] - across[it] * reach[it], -across[it]) }
    val banks = (stretchesOf(left, feature.edge, closed = false, random) + stretchesOf(right, feature.edge, closed = false, random))
        .map { stretch -> stretch to shoreDrawing(stretch.edge, stretch.spots, stretch.closed, half, random) }
    val area = polygonArea(water)
    val sunk = scatterIn(band(.8f), (area * SunkPerSquareMetre).roundToInt().coerceIn(2, 80), random)
        .map { stoneAt(it, .08f + .16f * random.nextFloat(), random) }
    // The current: short pale streaks along the way the water runs, scattered over it, as the
    // river reference draws flowing water instead of the still pond's net of light.
    val streaks = course.indices.flatMap { index ->
        // A wave mark lies mostly across the current, a little turned downstream.
        val flow = Offset(across[index].y, -across[index].x)
        val along = (across[index] * .85f + flow * .5f).let { it / it.getDistance() }
        List(((reach[index] * 2f) * StreaksPerSquareMetre * ShoreStep + random.nextFloat()).toInt()) {
            val middle = course[index] + across[index] * ((random.nextFloat() - .5f) * 1.6f * reach[index]) + flow * ((random.nextFloat() - .5f) * ShoreStep)
            val length = StreakLength * (.5f + random.nextFloat())
            middle - along * (length / 2f) to middle + along * (length / 2f)
        }
    }
    // A ford where a path crosses: flat stones laid across the water the way the path runs.
    val ford = stilesOn(course, paths).flatMap { (at, crossing) ->
        val index = (at / ShoreStep).roundToInt().coerceIn(0, course.size - 1)
        val span = reach[index] * 1.3f
        val stones = ArrayList<Stone>()
        var step = -span
        while (step <= span) {
            repeat(2) {
                val spot = crossing.at + crossing.across * step + crossing.along * ((random.nextFloat() - .5f) * FordWidth)
                stones += stoneAt(spot, FordStone * (.7f + .6f * random.nextFloat()), random, faceted = false)
            }
            step += FordStone * 1.4f
        }
        stones
    }.sortedByDescending { it.centre.y }
    val dampWobble = Wobble(random)
    val damp = DampBands.flatMap { (bandReach, _) -> listOf(ribbon(left, closed = false, -.1f, bandReach, dampWobble), ribbon(right, closed = false, -.1f, bandReach, dampWobble)) }
    return Stream(course, feature.size, water, band(.55f), band(.25f), sunk, streaks, ford, banks, damp)
}

private class Stream(
    private val course: List<Offset>,
    private val width: Float,
    private val water: List<Offset>,
    private val deep: List<Offset>,
    private val deepest: List<Offset>,
    private val sunk: List<Stone>,
    private val streaks: List<Pair<Offset, Offset>>,
    private val ford: List<Stone>,
    private val banks: List<Pair<Stretch, ShoreDrawing>>,
    private val damp: List<List<Offset>>,
) : FeatureShape {
    override fun DrawScope.drawFootprint(look: FeatureLook) {
        if (look.pixels(width) >= look.density * 3f) drawDamp(damp, look)
    }

    override val bounds = boundsOf(water).grownBy(1.5f)
    override val order = Stacking.Stream
    override val flat = true

    override fun DrawScope.draw(look: FeatureLook) {
        val palette = look.palette
        if (look.pixels(width) < look.density * 3f) {
            drawPath(
                pathThrough(course.map(look::screen), closed = false),
                palette.water[1],
                style = Stroke(width = look.density * 3f, cap = StrokeCap.Round, join = StrokeJoin.Round),
            )
            return
        }
        val edgeOfWater = pathThrough(water.map(look::screen), closed = true)
        drawPath(edgeOfWater, palette.water[0].copy(alpha = .30f), style = Stroke(width = look.pixels(.14f), join = StrokeJoin.Round))
        // Wide water is deeper all over: a river is darker than a brook, as the reference has it.
        drawPath(edgeOfWater, if (width >= RiverWidth) palette.water[1] else palette.water[0])
        clipPath(edgeOfWater) {
            drawPigment(edgeOfWater, palette.water[3], .30f, look)
            for (stone in sunk) drawStone(stone, look, underWater = .85f)
            drawPath(pathThrough(deep.map(look::screen), closed = true), palette.water[2].copy(alpha = .30f))
            drawPath(pathThrough(deepest.map(look::screen), closed = true), palette.water[2].copy(alpha = .25f))
            for ((_, drawing) in banks) with(drawing) { inWater(look) }
            if (look.pixels(StreakLength) > look.density * StreaksFromDp) {
                val streak = markWidth(look, .035f)
                val ink = palette.ripple.copy(alpha = .55f)
                for ((from, to) in streaks) {
                    // A wave mark: a shallow arc, bowed to one side, not a straight dash.
                    val start = look.screen(from)
                    val end = look.screen(to)
                    val bow = Offset(-(end.y - start.y), end.x - start.x) * .18f
                    val path = androidx.compose.ui.graphics.Path().apply { moveTo(start.x, start.y); quadraticTo((start.x + end.x) / 2f + bow.x, (start.y + end.y) / 2f + bow.y, end.x, end.y) }
                    drawPath(path, ink, style = Stroke(width = streak, cap = StrokeCap.Round))
                }
            }
            drawSunkenEdge(banks.filter { (_, drawing) -> drawing.shaded }.map { it.first }, look)
        }
        for ((_, drawing) in banks) with(drawing) { onShore(look) }
        for (stone in ford) drawStoneShadow(stone, look)
        for (stone in ford) drawStone(stone, look, underWater = 0f)
    }
}

private const val SunkPerSquareMetre = .15f
private const val EndLength = 1.5f
/** Streaks of current to a square metre of water, and their length (m). */
private const val StreaksPerSquareMetre = .05f
private const val StreakLength = 1.1f
/** A ford's width along the path, and the radius of its stones (m). */
private const val FordWidth = 1.2f
/** Metres from which a stream is a river, deeper in colour all over. */
private const val RiverWidth = 6f
private const val FordStone = .22f
private const val StreamPart = 37

/** The current is drawn while a streak is at least this many dp long. */
private const val StreaksFromDp = 4f
