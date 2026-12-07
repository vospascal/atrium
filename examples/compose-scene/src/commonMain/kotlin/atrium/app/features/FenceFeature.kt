package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import atrium.engine.FeatureDescription
import atrium.engine.FenceStyle
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.sin

/**
 * A fence: its line built in one [FenceStyle] (wire, rails or a dry stone wall, each drawn in its own
 * file), broken where a gate stands. A gate is a timber leaf hung on a stout post at one side of the
 * opening and swung part open, the same whatever the fence is built of. Where a path crosses, it
 * opens for a [Stile] instead.
 */
internal fun fenceShape(feature: FeatureDescription, paths: List<List<Offset>>): FeatureShape {
    val line = feature.points.map { Offset(it.x, it.y) }
    val gates = feature.gates.sorted()
    // A path that goes through a gate needs no stile there.
    val stiles = stilesOn(line, paths).filter { (at, _) -> gates.none { gate -> kotlin.math.abs(gate - at) < GateWidth / 2f } }
    val openings = (gates.map { it to GateWidth } + stiles.map { it.first to StileWidth }).sortedBy { it.first }
    val runs = runsBetween(line, openings)
    val random = featureRandom(feature.seed, FencePart)
    val built = fenceStyleDrawing(feature.style ?: FenceStyle.WIRE, runs, random)
    val leaves = gates.map { at ->
        val hinge = pointAlong(line, at - GateWidth / 2f)
        val latch = pointAlong(line, at + GateWidth / 2f)
        val along = latch - hinge
        val length = hypot(along.x, along.y).coerceAtLeast(.01f)
        val swing = GateSwing * (if (random.nextBoolean()) 1f else -1f)
        val turned = Offset(along.x * cos(swing) - along.y * sin(swing), along.x * sin(swing) + along.y * cos(swing)) * (GateLength / length)
        Gate(hinge, hinge + turned, latch)
    }
    val fence = Fence(line, built, leaves)
    return if (stiles.isEmpty()) fence else WithStiles(fence, stiles.map { it.second })
}

/** A gate: its hinge post, where the swung leaf's end lies, and the post it closes against. */
private class Gate(val hinge: Offset, val end: Offset, val latch: Offset)

private class Fence(private val line: List<Offset>, private val built: FenceStyleDrawing, private val gates: List<Gate>) : FeatureShape {
    override val bounds = boundsOf(line).grownBy(GateLength)
    override val order = Stacking.Fence
    override val flat = false

    override fun DrawScope.drawShadow(look: FeatureLook) {
        if (look.daylight < NoSun) return
        with(built) { drawShadow(look) }
        val shift = Offset(.25f, -.3f) * (.35f + .65f * look.daylight)
        val ink = look.palette.shadow.copy(alpha = .14f * look.daylight)
        for (gate in gates) drawLine(ink, look.screen(gate.hinge + shift), look.screen(gate.end + shift), strokeWidth = max(look.density * 2f, look.pixels(.2f)), cap = StrokeCap.Round)
    }

    override fun DrawScope.draw(look: FeatureLook) {
        with(built) { draw(look) }
        val palette = look.palette
        val post = max(look.density * 2f, look.pixels(GatePostRadius))
        for (gate in gates) {
            val hinge = look.screen(gate.hinge)
            val end = look.screen(gate.end)
            // The leaf: a broad timber bar, its lit top rail along it.
            drawLine(palette.timber[1], hinge, end, strokeWidth = max(look.density * 1.6f, look.pixels(.26f)), cap = StrokeCap.Round)
            drawLine(palette.timber[0], hinge, end, strokeWidth = max(look.density * .8f, look.pixels(.1f)), cap = StrokeCap.Round)
            for (at in listOf(hinge, look.screen(gate.latch))) {
                drawCircle(palette.fence, post, at)
                drawCircle(palette.timber[0].copy(alpha = .6f), post * .45f, at + Offset(-post * .25f, -post * .25f))
            }
        }
    }
}

/** The stretches of [line] left once each of [openings] (metres along it, and how wide) is cut out. */
private fun runsBetween(line: List<Offset>, openings: List<Pair<Float, Float>>): List<List<Offset>> {
    val length = line.zipWithNext { from, to -> hypot(to.x - from.x, to.y - from.y) }.sum()
    val cuts = ArrayList<Pair<Float, Float>>()
    var start = 0f
    for ((at, wide) in openings) {
        cuts += start to (at - wide / 2f)
        start = at + wide / 2f
    }
    cuts += start to length
    return cuts.filter { (from, to) -> to - from > .1f }.map { (from, to) -> stretchOf(line, from, to) }
}

/** The part of [line] from [from] to [to] metres along it, its corners kept. */
private fun stretchOf(line: List<Offset>, from: Float, to: Float): List<Offset> {
    val points = arrayListOf(pointAlong(line, from))
    var walked = 0f
    for ((start, end) in line.zipWithNext()) {
        walked += hypot(end.x - start.x, end.y - start.y)
        if (walked > from && walked < to) points += end
    }
    points += pointAlong(line, to)
    return points
}

private const val FencePart = 71
/** A gate's opening and its leaf (m), how far it stands open (radians), and its posts' radius (m). */
private const val GateWidth = 3.6f
private const val GateLength = 3.4f
private const val GateSwing = .55f
private const val GatePostRadius = .22f
private const val NoSun = .02f
