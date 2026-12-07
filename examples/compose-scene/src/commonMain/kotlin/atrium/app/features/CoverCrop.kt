package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.sin
import kotlin.random.Random

/**
 * A ripe cereal field: golden stalks all one way in drill rows, a pair of tractor tramlines every
 * eighteen metres, red poppies here and there, and a strip of grass round the edge where the drill
 * did not reach.
 */
internal fun coverCrop(outline: List<Offset>, random: Random): CoverDrawing {
    val bounds = boundsOf(outline)
    val middle = Offset((bounds.minX + bounds.maxX) / 2f, (bounds.minY + bounds.maxY) / 2f)
    val reach = hypot(bounds.maxX - bounds.minX, bounds.maxY - bounds.minY) / 2f + 1f
    val angle = random.nextFloat() * kotlin.math.PI.toFloat()
    val along = Offset(cos(angle), sin(angle))
    val ground = groundTexture(
        outline,
        TextureStyle(mottleStrength = .35f, strandsPerSquareMetre = 14f, strandLength = .35f, strandWidth = .02f, strandAlpha = .7f, spread = .35f, along = along),
        random,
    )
    val poppies = scatterIn(outline, (polygonArea(outline) * PoppiesPerSquareMetre).toInt(), random)
    return Crop(outline, ground, middle, reach, along, random.nextFloat() * TramlineStep, CellGrid(poppies, { it }, List(poppies.size) { random.nextFloat() }))
}

private class Crop(
    private val outline: List<Offset>,
    private val ground: GroundTexture,
    private val middle: Offset,
    private val reach: Float,
    /** The way the rows run, a unit vector. */
    private val along: Offset,
    private val tramlineShift: Float,
    private val poppies: CellGrid<Offset>,
) : CoverDrawing {
    override fun DrawScope.draw(look: FeatureLook) {
        val palette = look.palette
        with(ground) { draw(look, palette.crop) }
        val across = Offset(-along.y, along.x)
        fun line(offset: Float): Pair<Offset, Offset> {
            val centre = middle + across * offset
            return look.screen(centre - along * reach) to look.screen(centre + along * reach)
        }
        // The drill rows, faint under the stalks; zoomed out only every few, so they stay a texture.
        val stride = max(1, (look.density * MinRowGapDp / look.pixels(RowGap)).toInt() + 1)
        val rowInk = palette.crop[1].copy(alpha = .3f)
        val rowWidth = markWidth(look, .06f)
        var row = -reach
        var index = 0
        while (row < reach) {
            if (index % stride == 0) line(row).let { (from, to) -> drawLine(rowInk, from, to, strokeWidth = rowWidth) }
            row += RowGap
            index++
        }
        var tramline = -reach + tramlineShift
        while (tramline < reach) {
            for (wheel in listOf(0f, TramlineWidth)) line(tramline + wheel).let { (from, to) -> drawLine(palette.crop[7].copy(alpha = .8f), from, to, strokeWidth = markWidth(look, .3f)) }
            tramline += TramlineStep
        }
        val dot = maxOf(look.pixels(.09f), look.density)
        poppies.forEachVisible(this, look, .1f) { drawCircle(palette.crop[6], dot, look.screen(it)) }
        // The grass margin: the outline stroked twice its width, half of it inside the clip.
        val margin = pathThrough(outline.map(look::screen), closed = true)
        drawPath(margin, palette.pasture[0], style = Stroke(width = look.pixels(Margin * 2f), join = StrokeJoin.Round, cap = StrokeCap.Round))
        drawPath(margin, palette.pasture[3].copy(alpha = .35f), style = Stroke(width = look.pixels(Margin * 1.2f), join = StrokeJoin.Round, cap = StrokeCap.Round))
    }
}

/** Metres between drill rows, and the fewest dp between rows drawn. */
private const val RowGap = .35f
private const val MinRowGapDp = 4f
/** Metres between one pair of tramlines and the next, and between a pair's two wheels. */
private const val TramlineStep = 18f
private const val TramlineWidth = 1.8f
private const val PoppiesPerSquareMetre = .15f
/** Metres of grass round a crop's edge. */
private const val Margin = 1.2f
