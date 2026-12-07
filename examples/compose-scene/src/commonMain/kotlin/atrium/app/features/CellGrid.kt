package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.floor

/**
 * Marks scattered over a large area (a field's tufts, a pasture's rushes), kept in square cells of
 * [cell] metres so a frame draws only the cells on screen: a field of thousands of square metres
 * costs what its visible corner costs. Each mark also has a rank, 0 to 1, so zoomed out only the
 * lowest ranks are drawn and the field keeps its look at a fraction of the marks.
 */
internal class CellGrid<T>(items: List<T>, position: (T) -> Offset, ranks: List<Float>, private val cell: Float = GridCell) {
    private class Cell<T>(val minX: Float, val minY: Float, val marks: List<Pair<T, Float>>)

    private val cells: List<Cell<T>> = items.indices
        .groupBy { index -> position(items[index]).let { floor(it.x / cell).toInt() to floor(it.y / cell).toInt() } }
        .map { (key, indices) -> Cell(key.first * cell, key.second * cell, indices.map { items[it] to ranks[it] }) }

    /**
     * [action] for each mark in a cell that reaches the screen of [scope] (a mark may overhang its
     * cell by [overhang] metres), of the share of marks [look]'s zoom keeps.
     */
    fun forEachVisible(scope: DrawScope, look: FeatureLook, overhang: Float, action: (T) -> Unit) {
        val keep = keptShare(look)
        val origin = look.screen(Offset.Zero)
        val east = look.screen(Offset(1f, 0f)).x - origin.x
        val north = look.screen(Offset(0f, 1f)).y - origin.y
        if (east == 0f || north == 0f) return
        // The screen's corners in metres; north runs up the screen, so its sign is negative.
        val westEdge = minOf((0f - origin.x) / east, (scope.size.width - origin.x) / east) - overhang
        val eastEdge = maxOf((0f - origin.x) / east, (scope.size.width - origin.x) / east) + overhang
        val southEdge = minOf((0f - origin.y) / north, (scope.size.height - origin.y) / north) - overhang
        val northEdge = maxOf((0f - origin.y) / north, (scope.size.height - origin.y) / north) + overhang
        for (each in cells) {
            if (each.minX > eastEdge || each.minX + cell < westEdge || each.minY > northEdge || each.minY + cell < southEdge) continue
            for ((mark, rank) in each.marks) if (rank < keep) action(mark)
        }
    }
}

/**
 * The share of a field's marks drawn at [look]'s zoom: all from [FullDetailDp] dp a metre, fewer
 * below it as the square of the scale (marks per screen area stay even), never under a tenth.
 */
internal fun keptShare(look: FeatureLook): Float {
    val scale = look.pixelsPerMetre / look.density / FullDetailDp
    return (scale * scale).coerceIn(.1f, 1f)
}

private const val GridCell = 6f
private const val FullDetailDp = 40f
