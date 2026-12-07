package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import atrium.engine.FeatureDescription
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

/**
 * A rock as a landscape plan paints one: the pale boulder the shores use, at the rock's size and with
 * its cracks, two to five smaller stones lying round it, and a few tufts of grass at its foot that
 * tie it to the ground. Its shadow is longer the taller it stands for its width.
 */
internal fun rockShape(feature: FeatureDescription): FeatureShape {
    val at = feature.points.first().let { Offset(it.x, it.y) }
    val random = featureRandom(feature.seed, RockPart)
    val main = stoneAt(at, feature.size, random)
    // Smaller stones gathered to one side of it, as they break off and roll, each tried a few times
    // for a place clear of the others.
    val side = random.nextFloat() * (2.0 * PI).toFloat()
    val satellites = ArrayList<Stone>()
    repeat(2 + random.nextInt(4)) {
        repeat(Tries) {
            val angle = side + (random.nextFloat() - .5f) * 2.4f
            val radius = feature.size * (.18f + .27f * random.nextFloat())
            val distance = feature.size * (1.1f + .5f * random.nextFloat()) + radius * .6f
            val centre = at + Offset(cos(angle), sin(angle)) * distance
            if (satellites.none { (it.centre - centre).getDistance() < (it.radius + radius) * 1.3f }) {
                satellites += stoneAt(centre, radius, random)
                return@repeat
            }
        }
    }
    // Tufts of grass at its foot, just outside it, so they show.
    val tufts = List(6 + random.nextInt(5) + (feature.size * 4f).toInt()) {
        val angle = random.nextFloat() * (2.0 * PI).toFloat()
        val base = at + Offset(cos(angle), sin(angle)) * (feature.size * 1.1f + .05f + .3f * random.nextFloat())
        Tuft(base, angle, List(4 + random.nextInt(4)) { angle + (random.nextFloat() - .5f) * 2f }, BladeLength * (.6f + .8f * random.nextFloat()), random.nextInt(4))
    }
    // A rock as tall as it is wide casts about twice a low stone's shadow.
    val shadowLength = (.8f + feature.height / feature.size * .6f).coerceIn(.8f, 2.2f)
    return Rock(at, feature.size, main, satellites, tufts, shadowLength)
}

private class Tuft(val base: Offset, val facing: Float, val blades: List<Float>, val length: Float, val colour: Int)

private class Rock(
    private val centre: Offset,
    private val size: Float,
    private val main: Stone,
    private val satellites: List<Stone>,
    private val tufts: List<Tuft>,
    private val shadowLength: Float,
) : FeatureShape {
    override val bounds = Bounds(centre.x - size * 2.2f, centre.y - size * 2.2f, centre.x + size * 2.2f, centre.y + size * 2.2f)
    override val order = Stacking.Rock
    override val flat = false

    override fun DrawScope.drawShadow(look: FeatureLook) {
        drawStoneShadow(main, look, shadowLength)
        for (stone in satellites) drawStoneShadow(stone, look)
    }

    override fun DrawScope.draw(look: FeatureLook) {
        val greens = look.palette.bush
        val width = max(look.density * .9f, look.pixels(.02f))
        for (tuft in tufts) {
            val from = look.screen(tuft.base)
            val long = look.pixels(tuft.length)
            for (angle in tuft.blades) {
                drawLine(
                    greens[min(tuft.colour, greens.size - 1)].copy(alpha = .8f),
                    from, Offset(from.x + cos(angle) * long, from.y - sin(angle) * long),
                    strokeWidth = width, cap = StrokeCap.Round,
                )
            }
        }
        for (stone in satellites) drawStone(stone, look, underWater = 0f)
        drawStone(main, look, underWater = 0f)
    }
}

private const val RockPart = 21
private const val Tries = 8
/** Metres of a grass blade at a rock's foot, whatever the rock's size. */
private const val BladeLength = .2f
