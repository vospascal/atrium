package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin
import kotlin.random.Random

/**
 * A hay meadow just cut: short green stubble, the hay raked into loose wavering windrows across the
 * field, each a rope of straw strands, and round bales lying along them, rolled, with their shadows.
 */
internal fun coverHay(outline: List<Offset>, random: Random): CoverDrawing {
    val bounds = boundsOf(outline)
    val middle = Offset((bounds.minX + bounds.maxX) / 2f, (bounds.minY + bounds.maxY) / 2f)
    val reach = hypot(bounds.maxX - bounds.minX, bounds.maxY - bounds.minY) / 2f + 1f
    val angle = random.nextFloat() * kotlin.math.PI.toFloat()
    val along = Offset(cos(angle), sin(angle))
    val across = Offset(-along.y, along.x)
    val ground = groundTexture(outline, TextureStyle(strandsPerSquareMetre = 6f, strandLength = .22f, spread = 1.9f), random)
    val windrows = ArrayList<List<Offset>>()
    var offset = -reach + random.nextFloat() * WindrowGap
    while (offset < reach) {
        val phase = random.nextFloat() * 6.283f
        val points = ArrayList<Offset>()
        var step = -reach
        while (step <= reach) {
            points += middle + across * (offset + Waver * sin(step * .25f + phase)) + along * step
            step += WindrowStep
        }
        windrows += points
        offset += WindrowGap
    }
    // The straw: strands laid along each windrow, a little askew, spread across its width.
    val straw = ArrayList<Strand>()
    for (row in windrows) for ((from, to) in row.zipWithNext()) {
        if (!insidePolygon(outline, from)) continue
        val way = atan2(-(to.y - from.y), to.x - from.x)
        val side = Offset(-(to.y - from.y), to.x - from.x) / hypot(to.x - from.x, to.y - from.y).coerceAtLeast(.001f)
        repeat((WindrowStep * StrawPerMetre).toInt()) {
            val root = from + (to - from) * random.nextFloat() + side * ((random.nextFloat() - .5f) * WindrowWidth)
            straw += Strand(root, way + (random.nextFloat() - .5f) * .7f + if (random.nextBoolean()) 0f else kotlin.math.PI.toFloat(), StrawLength * (.6f + .6f * random.nextFloat()), random.nextInt(3))
        }
    }
    val bales = ArrayList<Offset>()
    val wanted = (polygonArea(outline) / AreaPerBale).toInt().coerceAtLeast(1)
    var tries = 0
    while (bales.size < wanted && tries < wanted * 20) {
        tries++
        val row = windrows[random.nextInt(windrows.size)]
        val spot = row[random.nextInt(row.size)]
        if (insidePolygon(outline, spot) && bales.none { (it - spot).getDistance() < BaleRadius * 3f }) bales += spot
    }
    return Hay(ground, windrows, CellGrid(straw, { it.root }, List(straw.size) { random.nextFloat() }), bales)
}

private class Hay(private val ground: GroundTexture, private val windrows: List<List<Offset>>, private val straw: CellGrid<Strand>, private val bales: List<Offset>) : CoverDrawing {
    override fun DrawScope.draw(look: FeatureLook) {
        val palette = look.palette
        with(ground) { draw(look, palette.hay) }
        // Under the strands each windrow's body, so it stays a rope when zoomed out and strands are few.
        val body = Stroke(width = look.pixels(WindrowWidth), cap = StrokeCap.Round, join = StrokeJoin.Round)
        for (row in windrows) drawPath(pathThrough(row.map(look::screen), closed = false), palette.hay[6].copy(alpha = .75f), style = body)
        val width = markWidth(look, .03f)
        val inks = listOf(palette.hay[7], palette.hay[6], palette.hay[8]).map { it.copy(alpha = .85f) }
        straw.forEachVisible(this, look, StrawLength) { drawStrand(it, inks[it.ink], width, look) }
        val radius = look.pixels(BaleRadius)
        val ring = Stroke(width = markWidth(look, .035f))
        for (bale in bales) {
            val at = look.screen(bale)
            drawCircle(palette.shadow.copy(alpha = .28f * look.daylight), radius * 1.05f, at + Offset(radius * .5f, radius * .55f))
            drawCircle(palette.hay[6], radius, at)
            drawCircle(palette.hay[8].copy(alpha = .6f), radius * .7f, at + Offset(-radius * .15f, -radius * .15f))
            var ringRadius = radius * .2f
            while (ringRadius < radius) {
                drawCircle(palette.hay[9].copy(alpha = .6f), ringRadius, at, style = ring)
                ringRadius += radius * .2f
            }
        }
    }
}

/** Metres between windrows, how far each wavers sideways, the step of its line, its width. */
private const val WindrowGap = 2.7f
private const val Waver = .45f
private const val WindrowStep = .6f
private const val WindrowWidth = .55f
/** Straw strands to a metre of windrow, and their length (m). */
private const val StrawPerMetre = 40f
private const val StrawLength = .45f
/** A round bale's radius (m), and the square metres of field to each bale. */
private const val BaleRadius = .7f
private const val AreaPerBale = 120f
