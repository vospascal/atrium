package atrium.app.features

import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.random.Random

/**
 * A sandy beach running into the water: dry sand on the shore with a damp darker strip at the water,
 * the sand showing pale through the shallows and fading toward the deep, and a few pebbles. Each
 * band narrows to nothing at the stretch's ends, so the beach fades into the edge beside it. The
 * shallows reach [shallowReach] metres into the water.
 */
internal fun shoreBeach(spots: List<ShoreSpot>, closed: Boolean, shallowReach: Float, random: Random): ShoreDrawing {
    val wobble = Wobble(random)
    val pebbles = ArrayList<Stone>()
    for (spot in spots) {
        if (random.nextFloat() < PebbleChance) {
            pebbles += stoneAt(spot.at + spot.outward * ((random.nextFloat() - .3f) * 1.2f), .05f + .1f * random.nextFloat(), random)
        }
    }
    return ShoreBeach(
        dry = ribbon(spots, closed, 0f, 1.1f, wobble),
        damp = ribbon(spots, closed, -.05f, .25f, wobble),
        shallows = ribbon(spots, closed, -shallowReach, .1f, wobble),
        nearShallows = ribbon(spots, closed, -shallowReach / 2f, .1f, wobble),
        pebbles = pebbles,
    )
}

private class ShoreBeach(
    private val dry: List<androidx.compose.ui.geometry.Offset>,
    private val damp: List<androidx.compose.ui.geometry.Offset>,
    private val shallows: List<androidx.compose.ui.geometry.Offset>,
    private val nearShallows: List<androidx.compose.ui.geometry.Offset>,
    private val pebbles: List<Stone>,
) : ShoreDrawing {
    override val shaded = false

    override fun DrawScope.inWater(look: FeatureLook) {
        drawPath(pathThrough(shallows.map(look::screen), closed = true), look.palette.bed[0].copy(alpha = .40f))
        drawPath(pathThrough(nearShallows.map(look::screen), closed = true), look.palette.bed[0].copy(alpha = .40f))
    }

    override fun DrawScope.onShore(look: FeatureLook) {
        val palette = look.palette
        val sand = pathThrough(dry.map(look::screen), closed = true)
        drawPath(sand, palette.bed[0])
        drawPigment(sand, palette.bed[1], .35f, look)
        drawPath(pathThrough(damp.map(look::screen), closed = true), palette.bed[1].copy(alpha = .45f))
        for (pebble in pebbles) drawStoneShadow(pebble, look)
        for (pebble in pebbles) drawStone(pebble, look, underWater = 0f)
    }
}

/** The chance of a pebble at each spot of the shore (one every 5 cm). */
private const val PebbleChance = .03f
