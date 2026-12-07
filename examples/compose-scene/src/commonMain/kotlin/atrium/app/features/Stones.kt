package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/**
 * A boulder or a pebble painted in watercolour, after the faceted rock Pascal picked: a pale lit
 * face with warm ochre and rust stains and grey mottling, a dark face turned from the light and cut
 * off by a ridge, colour pooled at the rim, a few bare-paper highlights, and a soft shadow. A boulder
 * is angular; a pebble is worn round and has no ridge. Everything is in units of [radius] round
 * [centre], from the stone's own random numbers.
 */
internal class Stone(
    val centre: Offset,
    val radius: Float,
    private val blob: List<Offset>,
    val tone: Int,
    /** The ridge between the lit face and the dark one, rim to rim; empty on a pebble. */
    private val ridge: List<Offset>,
    /** A softer second ridge, between the lit face and a half-lit one; empty on a pebble. */
    private val fold: List<Offset>,
    /** The warm stains on the lit face, each a small blob and which stain colour it is. */
    private val stains: List<Pair<List<Offset>, Int>>,
    /** Patches of bare paper where the light catches. */
    private val glints: List<List<Offset>>,
    /** How far the wash slipped from the outline as it was laid, in units of the radius. */
    private val slip: Offset,
) {
    fun outline(look: FeatureLook, scale: Float, shift: Offset): List<Offset> =
        blob.map { look.screen(Offset(centre.x + shift.x + it.x * scale * radius, centre.y + shift.y + it.y * scale * radius)) }

    fun screen(units: List<Offset>, look: FeatureLook): List<Offset> = units.map { look.screen(centre + it * radius) }

    val faceted get() = ridge.isNotEmpty()
    val ridgeLine get() = ridge
    val foldLine get() = fold
    val stainBlobs get() = stains
    val glintBlobs get() = glints
    val washSlip get() = slip
}

/** The way from the light (top left on the map, north-west) to the shade: south-east, a unit vector. */
private val AwayFromLight = Offset(.7071f, -.7071f)

/**
 * A stone at [centre] of about [radius] metres, its shape and colouring from [random]. A [faceted]
 * stone (a boulder) has a straight-sided outline and a ridge; otherwise it is a worn round pebble.
 */
internal fun stoneAt(centre: Offset, radius: Float, random: Random, faceted: Boolean = radius >= FacetedFrom): Stone {
    val turn = random.nextFloat() * (2.0 * PI).toFloat()
    val cornerCount = if (faceted) 6 + random.nextInt(4) else StoneCorners
    val corners = List(cornerCount) { corner ->
        val angle = (corner + random.nextFloat() * .6f) / cornerCount * (2.0 * PI).toFloat()
        val reach = if (faceted) .78f + .34f * random.nextFloat() else .8f + .3f * random.nextFloat()
        // A little longer one way than the other, and turned any way.
        val x = cos(angle) * reach * 1.15f
        val y = sin(angle) * reach * .88f
        Offset(x * cos(turn) - y * sin(turn), x * sin(turn) + y * cos(turn))
    }
    // A boulder keeps its corners, only a little softened; a pebble is rounded right through.
    val blob = if (faceted) jagged(corners + corners.first(), .04f, random).dropLast(1) else smoothThrough(corners, closed = true)
    val tone = random.nextInt(StoneTones)
    val slip = Offset(random.nextFloat() - .5f, random.nextFloat() - .5f) * .06f
    if (!faceted) return Stone(centre, radius, blob, tone, emptyList(), emptyList(), emptyList(), emptyList(), slip)
    // The ridge runs across the stone, square to the light give or take, a little toward the shade,
    // with a kink in it; the fold is a second, softer one on the lit side.
    fun crossing(offset: Float, wander: Float): List<Offset> {
        val angle = (random.nextFloat() - .5f) * wander
        val along = Offset(-AwayFromLight.y, AwayFromLight.x).let { Offset(it.x * cos(angle) - it.y * sin(angle), it.x * sin(angle) + it.y * cos(angle)) }
        val middle = AwayFromLight * offset + along * ((random.nextFloat() - .5f) * .3f)
        val kink = middle + AwayFromLight * ((random.nextFloat() - .5f) * .3f)
        // Broken along its length, as a dark wash's edge is where it met the dry paper.
        return jagged(listOf(middle - along * 1.6f, middle - along * .3f, kink, middle + along * .35f, middle + along * 1.6f), .05f, random)
    }
    val ridge = crossing(.1f + .3f * random.nextFloat(), 1.0f)
    val fold = crossing(-.25f - .3f * random.nextFloat(), 1.4f)
    // Stains run in streaks, as iron runs down a stone's face: blobs drawn long one way.
    val streak = random.nextFloat() * (2.0 * PI).toFloat()
    val stains = List(2 + random.nextInt(4)) {
        val at = Offset(random.nextFloat() - .5f, random.nextFloat() - .5f) * 1.1f - AwayFromLight * .2f
        val size = .1f + .16f * random.nextFloat()
        softBlob(at, size, random).map { point ->
            val local = point - at
            val along = cos(streak) * local.x + sin(streak) * local.y
            val across = -sin(streak) * local.x + cos(streak) * local.y
            at + Offset(cos(streak), sin(streak)) * (along * 2.2f) + Offset(-sin(streak), cos(streak)) * (across * .6f)
        } to random.nextInt(3)
    }
    // Bare paper where the light catches: mostly a sliver along the ridge on its lit side, where
    // the painter left the white beside the dark.
    val glints = List(1 + random.nextInt(3)) {
        val index = 2 + random.nextInt(ridge.size - 4)
        val along = (ridge[index + 1] - ridge[index - 1]).let { it / maxOf(it.getDistance(), 1e-4f) }
        val at = ridge[index] - AwayFromLight * (.06f + .04f * random.nextFloat())
        // A sliver: long along the ridge, thin across it.
        softBlob(Offset.Zero, .07f + .06f * random.nextFloat(), random).map { point ->
            at + along * (point.x * 2.4f) + Offset(-along.y, along.x) * (point.y * .45f)
        }
    }
    return Stone(centre, radius, blob, tone, ridge, fold, stains, glints, slip)
}

/** A small irregular blob round [at] of about [size], in a stone's units. */
private fun softBlob(at: Offset, size: Float, random: Random): List<Offset> =
    smoothThrough(List(6) { corner ->
        val angle = (corner + random.nextFloat() * .5f) / 6f * (2.0 * PI).toFloat()
        at + Offset(cos(angle), sin(angle)) * (size * (.6f + .6f * random.nextFloat()))
    }, closed = true)

/** [line] with a point between each two, nudged sideways by up to [amount] of a radius. */
private fun jagged(line: List<Offset>, amount: Float, random: Random): List<Offset> = line.indices.flatMap { index ->
    if (index == line.size - 1) return@flatMap listOf(line[index])
    val from = line[index]
    val to = line[index + 1]
    val across = (to - from).let { Offset(-it.y, it.x) / maxOf(it.getDistance(), 1e-4f) }
    List(3) { step ->
        val share = step / 3f
        from + (to - from) * share + across * (if (step == 0) 0f else (random.nextFloat() - .5f) * 2f * amount)
    }
}

/**
 * Draw only [stone]'s shadow, which falls to the bottom right, [length] times as long as a low
 * stone's (a tall rock casts a longer one); nothing at night or for a speck.
 */
internal fun DrawScope.drawStoneShadow(stone: Stone, look: FeatureLook, length: Float = 1f) {
    if (look.pixels(stone.radius) < FlatBelow * look.density || look.daylight <= .02f) return
    val shift = Offset(stone.radius * .38f, -stone.radius * .45f) * (length * (.35f + .65f * look.daylight))
    val shadow = pathThrough(stone.outline(look, 1.04f, shift), closed = true)
    drawPath(shadow, look.palette.shadow.copy(alpha = .22f * look.daylight))
    drawPigment(shadow, look.palette.shadow, .12f * look.daylight, look)
}

/**
 * Draw [stone], without its shadow. Under water ([underWater] above 0) it is muted toward the
 * water's colour and painted plainer.
 */
internal fun DrawScope.drawStone(stone: Stone, look: FeatureLook, underWater: Float) {
    if (look.pixels(stone.radius) < SmallestPixels) return
    val palette = look.palette
    val alpha = 1f - .7f * underWater
    val radius = stone.radius
    val body = pathThrough(stone.outline(look, 1f, Offset.Zero), closed = true)
    val tone = palette.pebbles[stone.tone]
    // Two washes of the body, the second slipped a little off the first, as a hand lays them.
    drawPath(pathThrough(stone.outline(look, 1f, stone.washSlip * radius), closed = true), tone.copy(alpha = .7f * alpha))
    drawPath(pathThrough(stone.outline(look, .985f, -stone.washSlip * radius), closed = true), tone.copy(alpha = .6f * alpha))
    val detailed = look.pixels(radius) > DetailFromPixels * look.density && underWater <= 0f
    // Seen from far off a stone is a pale fleck with a thin line round it: its dark side and shadow
    // at a few pixels make a ring of stones read as a wall standing up, not lying at the water.
    if (look.pixels(radius) < FlatBelow * look.density) {
        drawPath(body, palette.rockShade.copy(alpha = .35f * alpha), style = Stroke(width = look.density * .5f, join = StrokeJoin.Round))
        return
    }
    clipPath(body) {
        if (detailed) {
            drawPigment(body, palette.rockShade, .22f, look)
            for ((stain, colour) in stone.stainBlobs) {
                val path = pathThrough(stone.screen(stain, look), closed = true)
                drawPath(path, palette.stain[colour].copy(alpha = .20f))
                drawPigment(path, palette.stain[colour], .35f, look)
            }
        }
        if (stone.faceted) {
            // The half-lit face beyond the fold, then the dark face beyond the ridge, hard-edged as
            // a wash laid on a dry one is.
            drawPath(beyond(stone.foldLine, stone, look), palette.rockShade.copy(alpha = .16f * alpha))
            val dark = beyond(stone.ridgeLine, stone, look)
            drawPath(dark, palette.stoneDark.copy(alpha = .48f * alpha))
            // Darkest just past the ridge, where the second wash pooled against it.
            drawPath(dark, palette.stoneDark.copy(alpha = .22f * alpha), style = Stroke(width = look.pixels(radius * .14f), join = StrokeJoin.Round))
            if (detailed) drawPigment(dark, palette.stoneDark, .45f, look)
        } else {
            drawPath(pathThrough(stone.outline(look, .8f, Offset(radius * .2f, -radius * .22f)), closed = true), palette.rockShade.copy(alpha = .26f * alpha))
            drawPath(pathThrough(stone.outline(look, .55f, Offset(-radius * .2f, radius * .22f)), closed = true), palette.stoneLit.copy(alpha = .38f * alpha))
        }
        if (detailed) for (glint in stone.glintBlobs) drawPath(pathThrough(stone.screen(glint, look), closed = true), palette.stoneLit.copy(alpha = .6f))
        // Colour pooled at the rim, where the wash dried last: inside the edge only.
        drawPath(body, palette.rockShade.copy(alpha = .16f * alpha), style = Stroke(width = look.pixels(radius * .08f), join = StrokeJoin.Round))
    }
    drawPath(body, palette.rockShade.copy(alpha = .30f * alpha), style = Stroke(width = look.density * .6f, join = StrokeJoin.Round, cap = StrokeCap.Round))
}

/** The part of the plane on the shaded side of [line] (a stone's units), as a path to fill inside the stone. */
private fun beyond(line: List<Offset>, stone: Stone, look: FeatureLook): androidx.compose.ui.graphics.Path {
    val far = AwayFromLight * 3f
    val region = line + listOf(line.last() + far, line.first() + far)
    return pathThrough(stone.screen(region, look), closed = true)
}

private const val StoneCorners = 7
private const val StoneTones = 4
/** A stone from this radius (m) is a boulder, angular and faceted; a smaller one is a worn pebble. */
private const val FacetedFrom = .2f
/** A stone smaller than this on screen is not drawn: it would be a speck of noise. */
private const val SmallestPixels = 1.2f
/** The radius (dp) under which a stone is drawn flat, without its faces and shadow. */
private const val FlatBelow = 2f
/** The radius (dp) from which a stone shows its stains, mottling and glints. */
private const val DetailFromPixels = 4f
