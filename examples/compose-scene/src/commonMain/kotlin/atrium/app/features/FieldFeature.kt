package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import atrium.engine.Cover
import atrium.engine.FeatureDescription
import kotlin.math.hypot

/**
 * A field: an area of land under one cover (meadow, crop, hay, pasture or damp grassland, its own
 * file each), filling its outline edge to edge, as the fields of a map do. Its corners are rounded a
 * little, as a field's are where the plough turned; its sides stay straight, as fences and
 * hedges run.
 */
internal fun fieldShape(feature: FeatureDescription): FeatureShape {
    // Cut twice (Chaikin): straight sides as a map's fields have, corners rounded with no overshoot.
    val outline = cutCorners(cutCorners(feature.points.map { Offset(it.x, it.y) }, CornerCut), CornerCut / 3f)
    val cover = coverDrawing(feature.cover ?: Cover.MEADOW, outline, featureRandom(feature.seed, FieldPart))
    return Field(outline, cover)
}

private class Field(private val outline: List<Offset>, private val cover: CoverDrawing) : FeatureShape {
    override val bounds = boundsOf(outline)
    override val order = Stacking.Field
    override val flat = true

    override fun DrawScope.draw(look: FeatureLook) {
        val path = pathThrough(outline.map(look::screen), closed = true)
        clipPath(path) { with(cover) { draw(look) } }
    }
}

/** [polygon] with each corner cut [metres] back along both sides it joins, so it rounds off there. */
internal fun cutCorners(polygon: List<Offset>, metres: Float): List<Offset> = polygon.indices.flatMap { index ->
    val corner = polygon[index]
    val before = polygon[(index - 1 + polygon.size) % polygon.size]
    val after = polygon[(index + 1) % polygon.size]
    fun toward(other: Offset): Offset {
        val length = hypot(other.x - corner.x, other.y - corner.y)
        if (length <= 0f) return corner
        return corner + (other - corner) * (minOf(metres, length / 3f) / length)
    }
    listOf(toward(before), toward(after))
}

private const val FieldPart = 51
/**
 * Metres each field corner is rounded back: barely, since where three fields meet, rounder corners
 * leave a triangle of bare paper between them.
 */
private const val CornerCut = .4f

/**
 * A cover's ground: [base] over the whole field (the caller clips to it), and its broad pigment
 * blotches in [blotch], pinned to the ground so they do not swim as the map moves.
 */
internal fun DrawScope.fillCover(base: androidx.compose.ui.graphics.Color, blotch: androidx.compose.ui.graphics.Color, look: FeatureLook) {
    drawRect(base)
    look.groundPigment?.let { pigment ->
        drawRect(pigment, alpha = .5f, colorFilter = androidx.compose.ui.graphics.ColorFilter.tint(blotch, androidx.compose.ui.graphics.BlendMode.SrcIn))
    }
}

/** A mark's line width: never under a thin pixel line, and [metres] wide close up. */
internal fun markWidth(look: FeatureLook, metres: Float): Float = maxOf(look.density * .7f, look.pixels(metres))
