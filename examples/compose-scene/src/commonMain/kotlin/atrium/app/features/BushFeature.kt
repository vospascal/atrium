package atrium.app.features

import androidx.compose.ui.geometry.Offset
import atrium.engine.FeatureDescription

/** A bush: a small crown with a clump count that makes it denser than a tree's, in a more olive green and never sparse. */
internal fun bushShape(feature: FeatureDescription): FeatureShape {
    val at = feature.points.first()
    val crown = PlacedCrown(Offset(at.x, at.y), feature.size, layoutCrown(feature.seed, BushClumps, sparse = false), phaseOf(feature.seed))
    return CrownShape(listOf(crown), { it.bush }, Stacking.Bush)
}

private const val BushClumps = 150
