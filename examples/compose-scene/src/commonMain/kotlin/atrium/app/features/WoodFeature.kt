package atrium.app.features

import androidx.compose.ui.geometry.Offset
import atrium.engine.FeatureDescription
import kotlin.math.sqrt

/**
 * A wood: its outline filled with many overlapping crowns, over a soft wash of green, so a stand of
 * trees reads as one mass with a ragged edge. Crowns are jittered from a grid [WoodSpacing] radii
 * apart and kept when their centre lies inside; their size follows the wood's height. Round its
 * edge stand shrubs (hawthorn, hazel, blackthorn: the scrub a wood grows out into the field), a few
 * metres out from the canopy, over a verge of rank grass in the wood's shade.
 */
internal fun woodShape(feature: FeatureDescription): FeatureShape {
    val outline = feature.points.map { Offset(it.x, it.y) }
    val random = featureRandom(feature.seed, WoodPart)
    val natural = (feature.height * CrownOfHeight).coerceIn(MinimumCrown, MaximumCrown)
    // A wood too big for its crowns at their natural spacing gets fewer, larger crowns, so the
    // canopy still reaches its far side and a frame costs what a smaller wood's does.
    val crowded = polygonArea(outline) / (natural * WoodSpacing).let { it * it } / MostCrowns
    val base = natural * sqrt(crowded.coerceAtLeast(1f))
    val step = base * WoodSpacing
    val box = boundsOf(outline)
    val crowns = ArrayList<PlacedCrown>()
    var y = box.minY
    while (y <= box.maxY && crowns.size < MostCrowns) {
        var x = box.minX
        while (x <= box.maxX && crowns.size < MostCrowns) {
            val at = Offset(x + (random.nextFloat() - .5f) * step * .7f, y + (random.nextFloat() - .5f) * step * .7f)
            if (insidePolygon(outline, at)) {
                val seed = feature.seed + (crowns.size + 1).toULong() * 104729uL
                // A crown deep in the wood is mostly hidden by its neighbours: it needs fewer clumps.
                val clumps = if (distanceToOutline(outline, at) < base * 2f) WoodClumps else InnerClumps
                crowns += PlacedCrown(at, base * (.8f + .4f * random.nextFloat()), layoutCrown(seed, clumps, sparse = false), phaseOf(seed))
            }
            x += step
        }
        y += step
    }
    if (crowns.isEmpty()) crowns += PlacedCrown(polygonCentre(outline), base, layoutCrown(feature.seed, WoodClumps, sparse = false), phaseOf(feature.seed))
    val scrub = grownOutline(outline, ScrubOut)
    alongLine(scrub + scrub.first(), ScrubEvery).forEachIndexed { index, at ->
        if (random.nextFloat() < ScrubGaps) return@forEachIndexed
        val seed = feature.seed + (index + 1).toULong() * 7919uL
        val jitter = Offset(random.nextFloat() - .5f, random.nextFloat() - .5f) * (ScrubOut * .8f)
        crowns += PlacedCrown(at + jitter, ScrubRadius * (.7f + .6f * random.nextFloat()), layoutCrown(seed, ScrubClumps, sparse = false), phaseOf(seed))
    }
    crowns.sortByDescending { it.centre.y }
    // Only round the edge do the grass under the crowns and their shadows show; the middle is canopy.
    val edgeCrowns = crowns.filter { !insidePolygon(outline, it.centre) || distanceToOutline(outline, it.centre) < base * 2f }
    return CrownShape(
        crowns, { it.wood }, Stacking.Wood,
        wash = softOutline(outline, featureRandom(feature.seed, WoodWashPart)),
        verge = softOutline(grownOutline(outline, VergeOut), featureRandom(feature.seed, VergePart)),
        edge = edgeCrowns,
    )
}

private const val WoodPart = 11
private const val WoodWashPart = 12
private const val CrownOfHeight = .22f
private const val MinimumCrown = 1.5f
private const val MaximumCrown = 5f
private const val WoodSpacing = .85f
private const val MostCrowns = 150
private const val WoodClumps = 110
private const val InnerClumps = 45
private const val VergePart = 13
/** Metres out from the outline the shrubs stand and the verge reaches. */
private const val ScrubOut = 2.5f
private const val VergeOut = 4.5f
/** Metres between shrubs along the edge, the share of spots left open, a shrub's radius and its clumps. */
private const val ScrubEvery = 3.2f
private const val ScrubGaps = .3f
private const val ScrubRadius = 2f
private const val ScrubClumps = 110
