package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import atrium.engine.FeatureDescription
import kotlin.math.PI
import kotlin.math.max

/**
 * A dirt track, as the Dutch heath references draw one: a pale sandy line worn by feet, wandering a
 * little either side of where it was laid out, its edge softly darker, flecked with footprints, and
 * grass leaning in over both sides so it lies in the ground and not on it.
 */
internal fun pathShape(feature: FeatureDescription): FeatureShape {
    val random = featureRandom(feature.seed, PathPart)
    val laid = alongLine(smoothThrough(feature.points.map { Offset(it.x, it.y) }, closed = false), WanderStep)
    // Feet do not keep to the line: each point nudged sideways, the nudges smoothed into a wander.
    val wandered = laid.indices.map { index ->
        val along = laid[(index + 1).coerceAtMost(laid.size - 1)] - laid[(index - 1).coerceAtLeast(0)]
        val length = max(along.getDistance(), 1e-4f)
        val ends = index == 0 || index == laid.size - 1
        laid[index] + Offset(-along.y / length, along.x / length) * (if (ends) 0f else (random.nextFloat() - .5f) * 2f * Wander)
    }
    val line = smoothThrough(wandered, closed = false)
    val half = feature.size / 2f
    val prints = alongLine(line, 1f / PrintsPerMetre).map { at -> at + Offset(random.nextFloat() - .5f, random.nextFloat() - .5f) * (half * 1.2f) }
    val spots = alongLine(line, GrassStep)
    val grass = spots.indices.flatMap { index ->
        val along = spots[(index + 1).coerceAtMost(spots.size - 1)] - spots[(index - 1).coerceAtLeast(0)]
        val length = max(along.getDistance(), 1e-4f)
        val side = Offset(-along.y / length, along.x / length)
        listOf(-1f, 1f).map { which ->
            // Grass at each edge, leaning in over the earth.
            val jitter = Offset(random.nextFloat() - .5f, random.nextFloat() - .5f) * .3f
            Strand(spots[index] + jitter + side * (which * half * .9f), (-PI / 2.0).toFloat() + (random.nextFloat() - .5f) * 2.4f, .3f * (.6f + .6f * random.nextFloat()), random.nextInt(3))
        }
    }
    return Track(line, feature.size, CellGrid(prints, { it }, List(prints.size) { random.nextFloat() }), CellGrid(grass, { it.root }, List(grass.size) { random.nextFloat() }))
}

private class Track(private val line: List<Offset>, private val width: Float, private val prints: CellGrid<Offset>, private val grass: CellGrid<Strand>) : FeatureShape {
    override val bounds = boundsOf(line).grownBy(width / 2f + Wander + .5f)
    override val order = Stacking.Path
    override val flat = true

    override fun DrawScope.draw(look: FeatureLook) {
        val palette = look.palette
        val path = pathThrough(line.map(look::screen), closed = false)
        fun stroke(metres: Float) = Stroke(width = max(look.density, look.pixels(metres)), cap = StrokeCap.Round, join = StrokeJoin.Round)
        drawPath(path, palette.path[1].copy(alpha = .45f), style = stroke(width * 1.25f))
        drawPath(path, palette.path[0].copy(alpha = .9f), style = stroke(width))
        val dot = maxOf(look.pixels(.035f), look.density * .7f)
        prints.forEachVisible(this, look, .1f) { drawCircle(palette.path[2].copy(alpha = .6f), dot, look.screen(it)) }
        val blade = markWidth(look, .025f)
        val inks = listOf(palette.pasture[3], palette.pasture[4], palette.pasture[3]).map { it.copy(alpha = .85f) }
        grass.forEachVisible(this, look, .4f) { drawStrand(it, inks[it.ink], blade, look) }
    }
}

private const val PathPart = 81
/** Metres between the points nudged, and how far a track wanders either side of its line. */
private const val WanderStep = 3f
private const val Wander = .8f
/** Footprint flecks to a metre of track, and metres between tufts along its edges. */
private const val PrintsPerMetre = 7f
private const val GrassStep = .5f
