package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.hypot
import kotlin.math.max

/**
 * A stile: where a path crosses a hedge or a fence, a gap with a post either side and two timber
 * steps laid across it the way the path runs, for walkers to climb over and stock not to. It stands
 * [at] the crossing, the boundary running [along] (a unit vector) and the path [across] it.
 */
internal class Stile(val at: Offset, val along: Offset, val across: Offset)

/**
 * Where each of [paths] crosses [line]: the metres along [line] and a [Stile] there. A path
 * crossing twice gives two.
 */
internal fun stilesOn(line: List<Offset>, paths: List<List<Offset>>): List<Pair<Float, Stile>> {
    val found = ArrayList<Pair<Float, Stile>>()
    var walked = 0f
    for ((from, to) in line.zipWithNext()) {
        val side = to - from
        val sideLength = hypot(side.x, side.y)
        if (sideLength <= 0f) continue
        for (path in paths) for ((start, end) in path.zipWithNext()) {
            val step = end - start
            val denominator = side.x * step.y - side.y * step.x
            if (denominator == 0f) continue
            val gap = start - from
            val onSide = (gap.x * step.y - gap.y * step.x) / denominator
            val onStep = (gap.x * side.y - gap.y * side.x) / denominator
            if (onSide !in 0f..1f || onStep !in 0f..1f) continue
            val stepLength = hypot(step.x, step.y).coerceAtLeast(.0001f)
            found += (walked + onSide * sideLength) to Stile(from + side * onSide, side / sideLength, step / stepLength)
        }
        walked += sideLength
    }
    return found.sortedBy { it.first }
}

/** [inner] with [stiles] drawn over it: a hedge or a fence crossed by paths. */
internal class WithStiles(private val inner: FeatureShape, private val stiles: List<Stile>) : FeatureShape by inner {
    override fun DrawScope.drawShadow(look: FeatureLook) {
        with(inner) { drawShadow(look) }
        if (look.daylight < .02f) return
        val shift = Offset(.25f, -.3f) * (.35f + .65f * look.daylight)
        val ink = look.palette.shadow.copy(alpha = .14f * look.daylight)
        for (stile in stiles) for (step in steps(stile)) drawLine(ink, look.screen(step.first + shift), look.screen(step.second + shift), strokeWidth = max(look.density * 1.5f, look.pixels(.2f)), cap = StrokeCap.Round)
    }

    override fun DrawScope.draw(look: FeatureLook) {
        with(inner) { draw(look) }
        val palette = look.palette
        for (stile in stiles) {
            for (step in steps(stile)) {
                val from = look.screen(step.first)
                val to = look.screen(step.second)
                drawLine(palette.timber[1], from, to, strokeWidth = max(look.density * 1.4f, look.pixels(.22f)), cap = StrokeCap.Round)
                drawLine(palette.timber[0], from, to, strokeWidth = max(look.density * .6f, look.pixels(.08f)), cap = StrokeCap.Round)
            }
            val post = max(look.density * 1.6f, look.pixels(PostRadius))
            for (side in listOf(-1f, 1f)) drawCircle(palette.fence, post, look.screen(stile.at + stile.along * (side * StileWidth / 2f)))
        }
    }

    /** A stile's two steps: boards the way the path runs, one either side of the boundary. */
    private fun steps(stile: Stile): List<Pair<Offset, Offset>> = listOf(-1f, 1f).map { side ->
        val middle = stile.at + stile.along * (side * StileWidth * .2f)
        middle - stile.across * (StepLength / 2f) to middle + stile.across * (StepLength / 2f)
    }
}

/** Metres a stile's gap is wide, its steps long, and its posts' radius. */
internal const val StileWidth = 1.4f
private const val StepLength = 1.3f
private const val PostRadius = .14f
