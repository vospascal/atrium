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
 * A pond as a planted garden plan paints one: teal water, darker where it is deep, with a faint net
 * of pale light lines over it (the caustics a sunlit pond throws on its bed), a few stones showing
 * through near the edge, and a ring of pale boulders along the shore, half in the water, each with
 * its shadow, or, as the pond's `edge` says, stretches of grassy bank, reeds or beach (`Shore.kt`).
 * Drawn on the ground, under every crown's shadow.
 */
internal fun pondShape(feature: FeatureDescription): FeatureShape {
    val random = featureRandom(feature.seed, PondPart)
    val outline = softOutline(feature.points.map { Offset(it.x, it.y) }, random)
    val area = polygonArea(outline)
    val middle = polygonCentre(outline)
    val bounds = boundsOf(outline)
    // The deep lies off the middle, so the darker water is not a bullseye.
    val deep = middle + Offset((random.nextFloat() - .5f) * .3f * (bounds.maxX - bounds.minX), (random.nextFloat() - .5f) * .3f * (bounds.maxY - bounds.minY))
    val sunk = scatterIn(scaledAbout(outline, middle, .85f), (area * SunkPerSquareMetre).roundToInt().coerceIn(4, 120), random)
        .map { stoneAt(it, .12f + .22f * random.nextFloat(), random) }
    // The deep: many thin washes, each a roughened copy of the shore shrunk toward a point near the
    // deep, so the darkening comes gradually and blotchy instead of in contour steps.
    val washes = List(DeepWashes) { layer ->
        val shrink = .95f - .7f * layer / (DeepWashes - 1f)
        val about = deep + Offset((random.nextFloat() - .5f) * .6f, (random.nextFloat() - .5f) * .6f)
        softOutline(scaledAbout(outline, about, shrink), random)
    }
    // The light net: the Voronoi cells of sites jittered on a grid, rounded a little.
    val sites = ArrayList<Offset>()
    var y = bounds.minY - CellStep
    while (y < bounds.maxY + CellStep) {
        var x = bounds.minX - CellStep
        while (x < bounds.maxX + CellStep) {
            sites += Offset(x + (random.nextFloat() - .5f) * CellStep * .9f, y + (random.nextFloat() - .5f) * CellStep * .9f)
            x += CellStep
        }
        y += CellStep
    }
    val cells = voronoiCells(sites, CellStep * 1.5f).zip(sites)
        .filter { (cell, site) -> cell.size >= 3 && insidePolygon(scaledAbout(outline, middle, 1.15f), site) }
        .map { (cell, site) -> scaledAbout(cell, site, .94f) }
    val shore = shoreStretches(outline, feature.edge, random).map { stretch ->
        stretch to shoreDrawing(stretch.edge, stretch.spots, stretch.closed, PondRoom, random)
    }
    // The damp green ring the water keeps round it, drawn last from the random numbers so the rest of
    // the pond is the same picture it was before the ring.
    val dampWobble = Wobble(random)
    val spots = shore.flatMap { (stretch, _) -> stretch.spots }
    val damp = DampBands.map { (reach, _) -> ribbon(spots, closed = true, -.1f, reach, dampWobble) }
    return Pond(outline, washes, sunk, cells, shore, damp)
}

private class Pond(
    private val outline: List<Offset>,
    private val washes: List<List<Offset>>,
    private val sunk: List<Stone>,
    private val cells: List<List<Offset>>,
    private val shore: List<Pair<Stretch, ShoreDrawing>>,
    private val damp: List<List<Offset>>,
) : FeatureShape {
    override fun DrawScope.drawFootprint(look: FeatureLook) = drawDamp(damp, look)

    override val bounds = boundsOf(outline).grownBy(.8f)
    override val order = Stacking.Pond
    override val flat = true

    override fun DrawScope.draw(look: FeatureLook) {
        val palette = look.palette
        val edgeOfWater = pathThrough(outline.map(look::screen), closed = true)
        // The water bleeds a little into the paper past its edge, as a wet wash does.
        drawPath(edgeOfWater, palette.water[0].copy(alpha = .30f), style = Stroke(width = look.pixels(.18f), join = StrokeJoin.Round))
        drawPath(edgeOfWater, palette.water[0])
        clipPath(edgeOfWater) {
            drawPigment(edgeOfWater, palette.water[3], .30f, look)
            for (stone in sunk) drawStone(stone, look, underWater = .85f)
            for (wash in washes) drawPath(pathThrough(wash.map(look::screen), closed = true), palette.water[2].copy(alpha = DeepAlpha))
            for ((_, drawing) in shore) with(drawing) { inWater(look) }
            // The light net on the bed, faint, and only where it is large enough to be lines.
            if (look.pixels(CellStep) > look.density * NetFromDp) {
                val net = Stroke(width = minOf(look.density * .8f, look.pixels(CellStep) * .06f), join = StrokeJoin.Round)
                for (cell in cells) drawPath(pathThrough(cell.map(look::screen), closed = true), palette.ripple.copy(alpha = .13f), style = net)
            }
            drawSunkenEdge(shore.filter { (_, drawing) -> drawing.shaded }.map { it.first }, look)
        }
        for ((_, drawing) in shore) with(drawing) { onShore(look) }
    }
}

/** How many washes make the deep, and how much of the deep water's colour each lays down. */
private const val DeepWashes = 7
private const val DeepAlpha = .14f
private const val SunkPerSquareMetre = .2f
/** Metres between the light net's cells. */
private const val CellStep = .9f
private const val PondPart = 31

/** The light net is drawn while its cells are at least this many dp across, as it is at the map's usual zoom. */
private const val NetFromDp = 4f
