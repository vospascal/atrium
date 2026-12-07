package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import atrium.engine.Edge
import kotlin.math.max
import kotlin.random.Random

/** A place on a pond's shore (metres) and the way out of the water there, a unit vector. */
internal class ShoreSpot(val at: Offset, val outward: Offset)

/** One stretch of shore, drawn as its edge is: boulders, a grassy bank, reeds or a beach. */
internal interface ShoreDrawing {
    /** Drawn inside the water, clipped to it, under the light net: what shows through the shallows. */
    fun DrawScope.inWater(look: FeatureLook) {}

    /** Drawn after the water: what stands on the shore or in the shallows. */
    fun DrawScope.onShore(look: FeatureLook)

    /** Whether the bank's shade lies in the water along it: not where a beach runs in. */
    val shaded: Boolean get() = true
}

/**
 * The stretch for [edge] along [spots], its details from [random]. [room] is how many metres of water
 * lie inside the bank (a brook's half-width; a pond has plenty): boulders, reeds and shallows are
 * sized to it, so they never choke a narrow brook. The one place each edge is named.
 */
internal fun shoreDrawing(edge: Edge, spots: List<ShoreSpot>, closed: Boolean, room: Float, random: Random): ShoreDrawing {
    val scale = (room / RoomForFullSize).coerceIn(.3f, 1f)
    return when (edge) {
        Edge.BOULDERS -> shoreBoulders(spots, scale, random)
        Edge.GRASS -> shoreGrass(spots, closed, random)
        Edge.REEDS -> shoreReeds(spots, scale, random)
        Edge.BEACH -> shoreBeach(spots, closed, minOf(room * .7f, 1.6f), random)
    }
}

/** Metres of water inside a bank from which its boulders and reeds are at their full size. */
private const val RoomForFullSize = 1.5f
/** Metres of water a pond is taken to have inside its shore. */
internal const val PondRoom = 3f

/** A stretch of shore: its edge, its spots, and whether it is the whole shore, closing on itself. */
internal class Stretch(val edge: Edge, val spots: List<ShoreSpot>, val closed: Boolean)

/** The shore of [outline] cut into stretches, as [stretchesOf] cuts it. */
internal fun shoreStretches(outline: List<Offset>, edges: List<Edge>, random: Random): List<Stretch> {
    val middle = polygonCentre(outline)
    val dense = alongLine(outline + outline.first(), ShoreStep)
    val spots = dense.indices.map { index ->
        val back = dense[(index - 1 + dense.size) % dense.size]
        val next = dense[(index + 1) % dense.size]
        val along = next - back
        val length = max(along.getDistance(), 1e-4f)
        var outward = Offset(along.y / length, -along.x / length)
        val fromMiddle = dense[index] - middle
        if (outward.x * fromMiddle.x + outward.y * fromMiddle.y < 0f) outward = -outward
        ShoreSpot(dense[index], outward)
    }
    return stretchesOf(spots, edges, closed = true, random)
}

/**
 * A bank of [spots] cut into stretches: one stretch where there is one [edges] choice (closed if the
 * bank runs round, as a pond's does), otherwise stretches of 2.5 to 6 m, each taking a choice from
 * the list other than the one before it, so water of boulders and reeds alternates them in runs.
 */
internal fun stretchesOf(spots: List<ShoreSpot>, edges: List<Edge>, closed: Boolean, random: Random): List<Stretch> {
    val choices = edges.ifEmpty { listOf(Edge.BOULDERS) }
    if (choices.distinct().size == 1) return listOf(Stretch(choices.first(), spots, closed))
    val stretches = ArrayList<Stretch>()
    var start = 0
    var previous: Edge? = null
    while (start < spots.size) {
        val length = ((StretchShortest + random.nextFloat() * (StretchLongest - StretchShortest)) / ShoreStep).toInt()
        val end = minOf(spots.size, start + length)
        val edge = choices.filter { it != previous }.let { it[random.nextInt(it.size)] }
        stretches += Stretch(edge, spots.subList(start, end), closed = false)
        previous = edge
        start = end
    }
    return stretches
}

/** Metres between the shore's spots, and the shortest and longest stretch of one edge. */
internal const val ShoreStep = .05f
private const val StretchShortest = 2.5f
private const val StretchLongest = 6f

/**
 * A band along [spots] as a closed outline (metres): from [inner] to [outer] metres out of the
 * water at each spot (negative is into it), its width wandering with [wobble] and, on a stretch that
 * is not the whole shore, narrowing to nothing over its last metre at each end, so one edge fades
 * into the next instead of stopping in a rounded cap.
 */
internal fun ribbon(spots: List<ShoreSpot>, closed: Boolean, inner: Float, outer: Float, wobble: Wobble): List<Offset> {
    val count = spots.size
    fun reach(index: Int): Float {
        if (closed) return wobble.at(index)
        val fromEnd = minOf(index, count - 1 - index) * ShoreStep / TaperLength
        val taper = fromEnd.coerceIn(0f, 1f).let { it * it * (3f - 2f * it) }
        return taper * wobble.at(index)
    }
    val out = spots.mapIndexed { index, spot -> spot.at + spot.outward * (outer * reach(index)) }
    val back = spots.indices.reversed().map { index -> spots[index].at + spots[index].outward * (inner * reach(index)) }
    return out + back
}

/** A slow wander of a band's width along the shore, 0.6 to 1.4 of itself, from two waves of their own phase. */
internal class Wobble(random: Random) {
    private val first = random.nextFloat() * 6.283f
    private val second = random.nextFloat() * 6.283f

    fun at(index: Int): Float {
        val metres = index * ShoreStep
        return 1f + .25f * kotlin.math.sin(metres * 1.3f + first) + .15f * kotlin.math.sin(metres * 3.1f + second)
    }
}

private const val TaperLength = 1f

/**
 * The lusher, damper grass round water: bands out from the shore, each [DampBands] reach (m) and
 * alpha, their width wandering, so the water sits in green it has watered and not on bare paper.
 * The bands come in the order of [DampBands], two per band for a brook's two banks.
 */
internal fun DrawScope.drawDamp(bands: List<List<Offset>>, look: FeatureLook) {
    val perBand = bands.size / DampBands.size
    bands.forEachIndexed { index, band ->
        val alpha = DampBands[index / perBand].second
        val path = pathThrough(band.map(look::screen), closed = true)
        drawPath(path, look.palette.damp.copy(alpha = alpha))
        drawPigment(path, look.palette.damp, alpha, look)
    }
}

/** The damp ring's bands: how far each reaches out of the water (m), and its alpha. */
internal val DampBands = listOf(1.6f to .15f, .8f to .2f)

/**
 * What makes water lie below the ground when seen from above: the bank on the sunny side (north-west,
 * top left) shades the water along it, and the far bank catches the light on the water's edge. Both
 * are the shore line moved toward the shade or the light and clipped by the water the caller draws
 * in, so the shade lies only along the north-west shore and the light only along the south-east.
 */
internal fun DrawScope.drawSunkenEdge(banks: List<Stretch>, look: FeatureLook) {
    val shadeShift = Offset(look.pixels(SunkenShift), look.pixels(SunkenShift))
    val shade = Stroke(width = maxOf(look.pixels(SunkenWidth), look.density * 2f), cap = StrokeCap.Round, join = StrokeJoin.Round)
    val light = Stroke(width = maxOf(look.pixels(SunkenWidth * .4f), look.density), cap = StrokeCap.Round, join = StrokeJoin.Round)
    for (stretch in banks) {
        val line = stretch.spots.map { look.screen(it.at) }
        drawPath(pathThrough(line.map { it + shadeShift }, stretch.closed), look.palette.water[3].copy(alpha = .45f), style = shade)
        drawPath(pathThrough(line.map { it - shadeShift * .5f }, stretch.closed), look.palette.ripple.copy(alpha = .35f), style = light)
    }
}

/** How far (m) the bank's shade reaches into the water, and how wide its band is. */
private const val SunkenShift = .22f
private const val SunkenWidth = .3f
