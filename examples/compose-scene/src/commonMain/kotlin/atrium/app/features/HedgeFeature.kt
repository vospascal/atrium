package atrium.app.features

import androidx.compose.ui.geometry.Offset
import atrium.engine.FeatureDescription
import kotlin.math.hypot

/**
 * A hedgerow: a row of small dense crowns along its line, in the dark greens of a wood, swelling and thinning as a laid hedge
 * does, each wandering a little off the line, and every twenty-odd metres a tree grown up out of it
 * (oak, ash: the hedgerow standards a map shows as the big crowns on a field's edge). The row is
 * drawn from the north down, so a southern crown lies over the one behind it, and the trees over the
 * row, being taller. Where a path crosses it, it is laid open for a [Stile].
 */
internal fun hedgeShape(feature: FeatureDescription, paths: List<List<Offset>>): FeatureShape {
    val line = feature.points.map { Offset(it.x, it.y) }
    val stiles = stilesOn(line, paths)
    // Where a path crosses, the hedge is laid open for its stile, and no tree stands in the way.
    fun clear(at: Offset, reach: Float) = stiles.none { (_, stile) -> (stile.at - at).getDistance() < reach }
    val random = featureRandom(feature.seed, HedgePart)
    val radius = (feature.size / 2f * HedgeRadiusOfWidth).coerceAtLeast(MinimumRadius)
    val row = alongLine(line, radius * HedgeSpacing).mapIndexed { index, at ->
        val seed = feature.seed + index.toULong() * 7919uL
        val swell = 1f - Swell + 2f * Swell * random.nextFloat()
        val wander = Offset(random.nextFloat() - .5f, random.nextFloat() - .5f) * (radius * Wander)
        PlacedCrown(at + wander, radius * swell, layoutCrown(seed, HedgeClumps, sparse = false), phaseOf(seed))
    }.filter { clear(it.centre, StileWidth / 2f + it.radius * .6f) }.sortedByDescending { it.centre.y }
    val trees = standardsAlong(line, random).mapIndexed { index, at ->
        val seed = feature.seed + (index + 1).toULong() * 104729uL
        PlacedCrown(at, StandardRadius * (.8f + .4f * random.nextFloat()), layoutCrown(seed, StandardClumps, sparse = false), phaseOf(seed))
    }.filter { clear(it.centre, it.radius + StileWidth) }.sortedByDescending { it.centre.y }
    val crowns = CrownShape(row + trees, { it.wood }, Stacking.Hedge)
    return if (stiles.isEmpty()) crowns else WithStiles(crowns, stiles.map { it.second })
}

/**
 * Where trees stand in a hedge along [line]: one every [StandardEvery] metres or so, the first a
 * seeded part of the way in; none in a hedge too short to have grown one.
 */
private fun standardsAlong(line: List<Offset>, random: kotlin.random.Random): List<Offset> {
    val length = line.zipWithNext { from, to -> hypot(to.x - from.x, to.y - from.y) }.sum()
    if (length < ShortestWithTree) return emptyList()
    val spots = ArrayList<Offset>()
    var at = StandardEvery * (.25f + .5f * random.nextFloat())
    while (at < length - StandardRadius) {
        spots += pointAlong(line, at)
        at += StandardEvery * (.7f + .6f * random.nextFloat())
    }
    return spots
}

private const val HedgePart = 61
/** A crown is a little wider than half the hedge's width, and the next stands this many radii on. */
private const val HedgeRadiusOfWidth = 1.3f
private const val HedgeSpacing = .55f
private const val MinimumRadius = .3f
private const val HedgeClumps = 60
/** How much a crown swells or thins (a share of its radius), and how far it wanders off the line (radii). */
private const val Swell = .25f
private const val Wander = .35f
/** A hedgerow tree: metres to the next, its crown's radius, its clumps; and the shortest hedge that has one. */
private const val StandardEvery = 22f
private const val StandardRadius = 4.5f
private const val StandardClumps = 220
private const val ShortestWithTree = 12f
