package atrium.app.features

import androidx.compose.ui.geometry.Offset
import atrium.engine.FeatureDescription
import kotlin.math.PI

/**
 * A birch from above: a light, airy crown of small pale leaves spread evenly, not crowding the
 * middle as a broadleaf's do, with fine twigs showing through, so it reads lighter and more open
 * than an oak beside it.
 */
internal fun birchShape(feature: FeatureDescription): FeatureShape {
    val at = feature.points.first()
    val random = featureRandom(feature.seed, BirchPart)
    val leaves = layoutCrown(feature.seed, BirchClumps, sparse = false, smallest = LeafSmallest, largest = LeafLargest, skew = BirchSkew)
    val twigs = List(Twigs) { Branch(random.nextFloat() * TwoPi, .3f + .35f * random.nextFloat(), TwigWidth) }
    val crown = PlacedCrown(Offset(at.x, at.y), feature.size, CrownLayout(leaves.clumps, twigs), phaseOf(feature.seed))
    return CrownShape(listOf(crown), { it.birch }, Stacking.Tree)
}

private const val BirchPart = 92
private const val TwoPi = (2.0 * PI).toFloat()
private const val BirchClumps = 260
/** A birch's clumps are small (radii) and spread nearly evenly over the crown. */
private const val LeafSmallest = .04f
private const val LeafLargest = .09f
private const val BirchSkew = .75f
/** Fine twigs, thinner than a broadleaf's branches. */
private const val Twigs = 7
private const val TwigWidth = .4f
