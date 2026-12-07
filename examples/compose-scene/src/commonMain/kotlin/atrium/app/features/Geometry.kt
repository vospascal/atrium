package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.random.Random

/*
 * Plain geometry in metres, x east and y north, for laying features out. Nothing here draws.
 */

/** The box that holds a feature on the ground, in metres. */
internal data class Bounds(val minX: Float, val minY: Float, val maxX: Float, val maxY: Float) {
    fun grownBy(metres: Float) = Bounds(minX - metres, minY - metres, maxX + metres, maxY + metres)
}

internal fun boundsOf(points: List<Offset>): Bounds = Bounds(
    points.minOf { it.x }, points.minOf { it.y }, points.maxOf { it.x }, points.maxOf { it.y },
)

/** Whether [point] lies inside the closed outline [polygon] (even-odd rule). */
internal fun insidePolygon(polygon: List<Offset>, point: Offset): Boolean {
    var inside = false
    var previous = polygon.last()
    for (corner in polygon) {
        if ((corner.y > point.y) != (previous.y > point.y) &&
            point.x < (previous.x - corner.x) * (point.y - corner.y) / (previous.y - corner.y) + corner.x
        ) inside = !inside
        previous = corner
    }
    return inside
}

/** The area of the outline (m²), whichever way it turns. */
internal fun polygonArea(polygon: List<Offset>): Float {
    var twice = 0f
    var previous = polygon.last()
    for (corner in polygon) {
        twice += previous.x * corner.y - corner.x * previous.y
        previous = corner
    }
    return abs(twice) / 2f
}

/** The mean of the corners: where a wash shrinks to. */
internal fun polygonCentre(polygon: List<Offset>): Offset =
    Offset(polygon.sumOf { it.x.toDouble() }.toFloat() / polygon.size, polygon.sumOf { it.y.toDouble() }.toFloat() / polygon.size)

/**
 * [count] points spread evenly at random inside [polygon]: as many as fit in a bounded number of
 * tries, so a sliver of an outline gives fewer and never loops.
 */
internal fun scatterIn(polygon: List<Offset>, count: Int, random: Random): List<Offset> {
    val box = boundsOf(polygon)
    val points = ArrayList<Offset>(count)
    var tries = 0
    while (points.size < count && tries < count * ScatterTries) {
        tries++
        val candidate = Offset(
            box.minX + random.nextFloat() * (box.maxX - box.minX),
            box.minY + random.nextFloat() * (box.maxY - box.minY),
        )
        if (insidePolygon(polygon, candidate)) points += candidate
    }
    return points
}

private const val ScatterTries = 30

/**
 * Points spaced [step] metres along the line through [line], the first at its start, so a hedge
 * or a fence is divided evenly however many corners it has.
 */
internal fun alongLine(line: List<Offset>, step: Float): List<Offset> {
    val spots = ArrayList<Offset>()
    var carried = 0f
    spots += line.first()
    for (index in 1 until line.size) {
        val from = line[index - 1]
        val to = line[index]
        val length = hypot(to.x - from.x, to.y - from.y)
        if (length <= 0f) continue
        var at = step - carried
        while (at <= length) {
            val along = at / length
            spots += Offset(from.x + (to.x - from.x) * along, from.y + (to.y - from.y) * along)
            at += step
        }
        carried = length - (at - step)
    }
    return spots
}

/** The point [distance] metres along [line] from its start (its ends if outside it). */
internal fun pointAlong(line: List<Offset>, distance: Float): Offset {
    var left = distance.coerceAtLeast(0f)
    for ((from, to) in line.zipWithNext()) {
        val length = hypot(to.x - from.x, to.y - from.y)
        if (left <= length && length > 0f) return from + (to - from) * (left / length)
        left -= length
    }
    return line.last()
}

/**
 * The outline [polygon] roughened a little and rounded, as a dense closed polyline, so a pond or a
 * patch of grass has a hand-drawn edge and not a corner at each point of the file. Each edge gets
 * a middle point nudged sideways by up to 6 % of its length, and a Catmull-Rom curve is run
 * through them all. Deterministic for a [random] made from a seed.
 */
internal fun softOutline(polygon: List<Offset>, random: Random): List<Offset> {
    val rough = ArrayList<Offset>(polygon.size * 2)
    for (index in polygon.indices) {
        val from = polygon[index]
        val to = polygon[(index + 1) % polygon.size]
        rough += from
        val dx = to.x - from.x
        val dy = to.y - from.y
        val length = hypot(dx, dy)
        if (length <= 0f) continue
        val nudge = (random.nextFloat() - .5f) * 2f * OutlineWobble * length
        rough += Offset((from.x + to.x) / 2f - dy / length * nudge, (from.y + to.y) / 2f + dx / length * nudge)
    }
    return smoothThrough(rough, closed = true)
}

private const val OutlineWobble = .06f
private const val CurveSteps = 6

/** A Catmull-Rom curve through [points], as a dense polyline; closed, it runs round and meets itself. */
internal fun smoothThrough(points: List<Offset>, closed: Boolean): List<Offset> {
    if (points.size < 3) return points
    val count = points.size
    fun at(index: Int) = if (closed) points[(index % count + count) % count] else points[index.coerceIn(0, count - 1)]
    val segments = if (closed) count else count - 1
    val curve = ArrayList<Offset>(segments * CurveSteps + 1)
    for (segment in 0 until segments) {
        val p0 = at(segment - 1)
        val p1 = at(segment)
        val p2 = at(segment + 1)
        val p3 = at(segment + 2)
        for (step in 0 until CurveSteps) {
            val t = step / CurveSteps.toFloat()
            val t2 = t * t
            val t3 = t2 * t
            fun axis(a: Float, b: Float, c: Float, d: Float) =
                .5f * (2f * b + (-a + c) * t + (2f * a - 5f * b + 4f * c - d) * t2 + (-a + 3f * b - 3f * c + d) * t3)
            curve += Offset(axis(p0.x, p1.x, p2.x, p3.x), axis(p0.y, p1.y, p2.y, p3.y))
        }
    }
    if (!closed) curve += points.last()
    return curve
}

/** [polygon] scaled by [factor] about [about]. */
internal fun scaledAbout(polygon: List<Offset>, about: Offset, factor: Float): List<Offset> =
    polygon.map { Offset(about.x + (it.x - about.x) * factor, about.y + (it.y - about.y) * factor) }

/**
 * [polygon] pushed [metres] outward at every corner, along the mean of its two sides' outward
 * normals, whichever way it turns: the band round a wood, a verge round its edge.
 */
internal fun grownOutline(polygon: List<Offset>, metres: Float): List<Offset> {
    var twice = 0f
    for (index in polygon.indices) {
        val from = polygon[index]
        val to = polygon[(index + 1) % polygon.size]
        twice += from.x * to.y - to.x * from.y
    }
    // Turning anticlockwise (positive area), a side's outward normal is its direction turned clockwise.
    val turn = if (twice >= 0f) 1f else -1f
    fun outward(from: Offset, to: Offset): Offset {
        val length = hypot(to.x - from.x, to.y - from.y).coerceAtLeast(.0001f)
        return Offset((to.y - from.y) / length, -(to.x - from.x) / length) * turn
    }
    return polygon.indices.map { index ->
        val corner = polygon[index]
        val normal = outward(polygon[(index - 1 + polygon.size) % polygon.size], corner) + outward(corner, polygon[(index + 1) % polygon.size])
        val length = hypot(normal.x, normal.y).coerceAtLeast(.0001f)
        corner + normal * (metres / length)
    }
}

/** How far [point] lies from the nearest side of the closed [polygon] (m). */
internal fun distanceToOutline(polygon: List<Offset>, point: Offset): Float = polygon.indices.minOf { index ->
    val from = polygon[index]
    val side = polygon[(index + 1) % polygon.size] - from
    val lengthSquared = side.x * side.x + side.y * side.y
    val along = if (lengthSquared <= 0f) 0f else (((point - from).x * side.x + (point - from).y * side.y) / lengthSquared).coerceIn(0f, 1f)
    (point - (from + side * along)).getDistance()
}

/** A closed or open [Path] through [points] already in pixels. */
internal fun pathThrough(points: List<Offset>, closed: Boolean): Path = Path().apply {
    points.forEachIndexed { index, point -> if (index == 0) moveTo(point.x, point.y) else lineTo(point.x, point.y) }
    if (closed) close()
}

/**
 * The Voronoi cell of each of [sites] (metres), as a polygon: the square of side 2·[reach] round the
 * site cut by the half-plane nearer to it than to each other site within 2·[reach]. A site whose
 * neighbours are all within that reach gets its true cell; one on the edge of the set a cell clipped
 * to its square, which a caller clips to its own outline anyway.
 */
internal fun voronoiCells(sites: List<Offset>, reach: Float): List<List<Offset>> = sites.map { site ->
    var cell = listOf(
        site + Offset(-reach, -reach), site + Offset(reach, -reach), site + Offset(reach, reach), site + Offset(-reach, reach),
    )
    for (other in sites) {
        if (other == site || (other - site).getDistanceSquared() > 4f * reach * reach) continue
        // Keep the side of the bisector nearer to the site: points p with (p - mid) · (other - site) <= 0.
        val middle = (site + other) / 2f
        val normal = other - site
        fun side(point: Offset) = (point.x - middle.x) * normal.x + (point.y - middle.y) * normal.y
        val kept = ArrayList<Offset>(cell.size + 1)
        for (index in cell.indices) {
            val from = cell[index]
            val to = cell[(index + 1) % cell.size]
            val fromSide = side(from)
            val toSide = side(to)
            if (fromSide <= 0f) kept += from
            if ((fromSide < 0f) != (toSide < 0f)) kept += from + (to - from) * (fromSide / (fromSide - toSide))
        }
        cell = kept
        if (cell.size < 3) break
    }
    cell
}
