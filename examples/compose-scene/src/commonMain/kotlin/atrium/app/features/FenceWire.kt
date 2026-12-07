package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.max

/** Posts and wire: a thin line strung between round posts every [PostSpacing] metres, each lit on its north-west side. */
internal fun fenceWire(runs: List<List<Offset>>): FenceStyleDrawing = Wire(runs, runs.flatMap { alongLine(it, PostSpacing) + it.last() })

private class Wire(private val runs: List<List<Offset>>, private val posts: List<Offset>) : FenceStyleDrawing {
    override fun DrawScope.drawShadow(look: FeatureLook) {
        val shift = Offset(.25f, -.3f) * (.35f + .65f * look.daylight)
        val ink = look.palette.shadow.copy(alpha = .12f * look.daylight)
        for (post in posts) drawCircle(ink, max(look.density * 1.6f, look.pixels(PostRadius)), look.screen(post + shift))
    }

    override fun DrawScope.draw(look: FeatureLook) {
        val ink = look.palette.fence
        for (run in runs) {
            val points = run.map(look::screen)
            for (index in 1 until points.size) drawLine(ink.copy(alpha = .7f), points[index - 1], points[index], strokeWidth = max(look.density * .8f, look.pixels(.03f)), cap = StrokeCap.Round)
        }
        val radius = max(look.density * 1.6f, look.pixels(PostRadius))
        for (post in posts) {
            val at = look.screen(post)
            drawCircle(ink, radius, at)
            drawCircle(look.palette.timber[0].copy(alpha = .55f), radius * .45f, at + Offset(-radius * .3f, -radius * .3f))
        }
    }
}

private const val PostSpacing = 2.5f
private const val PostRadius = .17f
