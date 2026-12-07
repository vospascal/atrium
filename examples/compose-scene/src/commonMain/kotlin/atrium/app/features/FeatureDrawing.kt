package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.drawscope.DrawScope
import atrium.engine.FeatureDescription

/** A feature of the scene with the shape laid out for it. */
internal class DrawnFeature(val feature: FeatureDescription, val shape: FeatureShape)

/**
 * The shapes of the scene's features, laid out once. Asked again with the same features it gives
 * the same shapes back, and only a feature that changed (its kind, outline, size, height or seed) is
 * laid out again, or all of them when a path changed, so a drag of a sound or a frame of wind costs
 * no layout.
 */
internal class FeatureShapes {
    private var held: Map<String, DrawnFeature> = emptyMap()
    private var heldPaths: List<List<Offset>> = emptyList()

    /** The features in the order they are drawn: low first, ties in the scene's order. */
    fun of(features: List<FeatureDescription>): List<DrawnFeature> {
        val next = LinkedHashMap<String, DrawnFeature>()
        // A path that moved moves the stiles of whatever it crosses, so then every feature is laid out again.
        val paths = features.filter { it.kind == atrium.engine.FeatureKind.PATH }.map { path -> path.points.map { Offset(it.x, it.y) } }
        val pathsKept = paths == heldPaths
        for (feature in features) {
            val before = held[feature.id]
            next[feature.id] = if (pathsKept && before != null && before.feature == feature) before else DrawnFeature(feature, shapeOf(feature, paths))
        }
        held = next
        heldPaths = paths
        return next.values.sortedBy { it.shape.order }
    }
}

/**
 * Every feature of [drawn] in the look of a watercolour plan: first what lies on the ground (grass,
 * water, reeds), then every shadow, then what stands, a taller kind over a lower. A feature whose box
 * is wholly off the canvas is skipped. Under it all the ground, a sage wash with broad blotches;
 * with [paper], its grain goes over all of it.
 */
internal fun DrawScope.drawFeatures(drawn: List<DrawnFeature>, look: FeatureLook, paper: Brush?) {
    drawGround(look)
    val onCanvas = drawn.filter { visible(it.shape.bounds.grownBy(FootprintReach), look) }
    for (item in onCanvas) with(item.shape) { drawFootprint(look) }
    for (item in onCanvas) if (item.shape.flat) with(item.shape) { draw(look) }
    for (item in onCanvas) with(item.shape) { drawShadow(look) }
    for (item in onCanvas) if (!item.shape.flat) with(item.shape) { draw(look) }
    if (paper != null) drawRect(paper)
}

/** The ground: a sage wash over the whole canvas, uneven in broad blotches as a large wash dries. */
private fun DrawScope.drawGround(look: FeatureLook) {
    drawRect(look.palette.ground)
    look.groundPigment?.let { pigment ->
        drawRect(pigment, alpha = .45f, colorFilter = androidx.compose.ui.graphics.ColorFilter.tint(look.palette.groundBlotch, androidx.compose.ui.graphics.BlendMode.SrcIn))
    }
}

/** Whether [bounds] (m) is on the canvas, with a margin for a crown's shadow and sway. */
internal fun DrawScope.visible(bounds: Bounds, look: FeatureLook): Boolean {
    val low = look.screen(Offset(bounds.minX, bounds.minY))
    val high = look.screen(Offset(bounds.maxX, bounds.maxY))
    // A crown's shadow and sway reach a little past its box.
    val margin = look.density * 24f
    return maxOf(low.x, high.x) >= -margin && minOf(low.x, high.x) <= size.width + margin &&
        maxOf(low.y, high.y) >= -margin && minOf(low.y, high.y) <= size.height + margin
}
