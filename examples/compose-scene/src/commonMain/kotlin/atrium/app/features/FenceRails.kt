package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.sin
import kotlin.random.Random

/**
 * A split-rail fence: two weathered timber rails seen from above as one broad bar with its lit edge,
 * a post every [PostSpacing] metres, and long grass left uncut where the mower could not reach.
 */
internal fun fenceRails(runs: List<List<Offset>>, random: Random): FenceStyleDrawing {
    val posts = runs.flatMap { alongLine(it, PostSpacing) + it.last() }
    val tufts = runs.flatMap { alongLine(it, TuftSpacing) }.map { at ->
        val side = Offset(random.nextFloat() - .5f, random.nextFloat() - .5f) * .4f
        (at + side) to List(4) { (-Math.PI / 2).toFloat() + (random.nextFloat() - .5f) * 2.4f }
    }
    return Rails(runs, posts, tufts)
}

private class Rails(private val runs: List<List<Offset>>, private val posts: List<Offset>, private val tufts: List<Pair<Offset, List<Float>>>) : FenceStyleDrawing {
    override fun DrawScope.drawShadow(look: FeatureLook) {
        val shift = Offset(.3f, -.35f) * (.35f + .65f * look.daylight)
        val ink = look.palette.shadow.copy(alpha = .14f * look.daylight)
        for (run in runs) {
            val points = run.map { look.screen(it + shift) }
            for (index in 1 until points.size) drawLine(ink, points[index - 1], points[index], strokeWidth = max(look.density * 2f, look.pixels(.18f)), cap = StrokeCap.Round)
        }
    }

    override fun DrawScope.draw(look: FeatureLook) {
        val palette = look.palette
        val long = max(look.density * 2f, look.pixels(.35f))
        val blade = max(look.density * .7f, look.pixels(.025f))
        for ((root, angles) in tufts) {
            val from = look.screen(root)
            for (angle in angles) drawLine(palette.hay[7].copy(alpha = .75f), from, Offset(from.x + cos(angle) * long, from.y + sin(angle) * long), strokeWidth = blade, cap = StrokeCap.Round)
        }
        for (run in runs) {
            val points = run.map(look::screen)
            for (index in 1 until points.size) {
                drawLine(palette.timber[1], points[index - 1], points[index], strokeWidth = max(look.density * 1.4f, look.pixels(.24f)), cap = StrokeCap.Round)
                drawLine(palette.timber[0], points[index - 1], points[index], strokeWidth = max(look.density * .6f, look.pixels(.08f)), cap = StrokeCap.Round)
            }
        }
        val radius = max(look.density * 1.5f, look.pixels(PostRadius))
        for (post in posts) drawCircle(palette.fence, radius, look.screen(post))
    }
}

private const val PostSpacing = 3f
private const val PostRadius = .16f
private const val TuftSpacing = .9f
