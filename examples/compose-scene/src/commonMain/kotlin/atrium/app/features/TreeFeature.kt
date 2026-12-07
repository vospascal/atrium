package atrium.app.features

import androidx.compose.ui.geometry.Offset
import atrium.engine.FeatureDescription
import kotlin.math.PI

/** A broadleaf (oak, ash, lime): one crown of [TreeClumps] clumps, sparse (fewer, with branches showing) for a third of seeds. */
internal fun broadleafShape(feature: FeatureDescription): FeatureShape {
    val at = feature.points.first()
    val crown = PlacedCrown(
        Offset(at.x, at.y),
        feature.size,
        layoutCrown(feature.seed, TreeClumps, isSparse(feature.seed)),
        phaseOf(feature.seed),
    )
    return CrownShape(listOf(crown), { it.tree }, Stacking.Tree)
}

/** The crown's own place in the wind's sway, from its seed, in radians. */
internal fun phaseOf(seed: ULong): Float = featureRandom(seed, PhasePart).nextFloat() * (2.0 * PI).toFloat()

private const val TreeClumps = 380
private const val PhasePart = 7
