package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.DrawScope
import atrium.engine.FenceStyle
import kotlin.random.Random

/** How one style of fence draws its [runs]: the stretches of its line between gates. */
internal interface FenceStyleDrawing {
    fun DrawScope.drawShadow(look: FeatureLook)
    fun DrawScope.draw(look: FeatureLook)
}

internal fun fenceStyleDrawing(style: FenceStyle, runs: List<List<Offset>>, random: Random): FenceStyleDrawing = when (style) {
    FenceStyle.WIRE -> fenceWire(runs)
    FenceStyle.RAILS -> fenceRails(runs, random)
    FenceStyle.WALL -> fenceWall(runs, random)
}
