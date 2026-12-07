package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/**
 * The ground every field cover is painted on, as the textured references paint it: a base colour
 * mottled in broad soft blotches darker and paler, and the whole surface made of fine strands (grass
 * blades, stubble, stalks), not marks dotted on a flat colour. A cover adds what is its own on top.
 *
 * The colours come as a cover's list from the palette, which every cover lays out the same way:
 * ground, mottle dark, mottle light, then three strand inks dark, mid and light.
 */
internal class GroundTexture(private val style: TextureStyle, private val mottle: CellGrid<Blot>, private val strands: CellGrid<Strand>) {
    fun DrawScope.draw(look: FeatureLook, colours: List<Color>) {
        drawRect(colours[0])
        mottle.forEachVisible(this, look, style.mottleLargest) { drawBlot(it, if (it.tone == 0) colours[1] else colours[2], style.mottleStrength, look) }
        val width = markWidth(look, style.strandWidth)
        val inks = listOf(colours[3], colours[4], colours[5]).map { it.copy(alpha = style.strandAlpha) }
        strands.forEachVisible(this, look, style.strandLength) { strand ->
            val from = look.screen(strand.root)
            val long = maxOf(look.pixels(strand.length), look.density * 1.5f)
            drawLine(inks[strand.ink], from, Offset(from.x + cos(strand.angle) * long, from.y + sin(strand.angle) * long), strokeWidth = width, cap = StrokeCap.Round)
        }
    }
}

/**
 * How a cover's ground is textured: its blotches (per m², the widest radius, how strong) and its
 * strands (per m², their length and width in metres, how opaque). Strands stand up, fanned [spread]
 * radians either way, or lie [along] a way on the ground (a crop's rows, metres east and north).
 */
internal class TextureStyle(
    val mottlePerSquareMetre: Float = .06f,
    val mottleLargest: Float = 4.5f,
    val mottleStrength: Float = .45f,
    val strandsPerSquareMetre: Float,
    val strandLength: Float,
    val strandWidth: Float = .022f,
    val strandAlpha: Float = .75f,
    val spread: Float = 1.6f,
    val along: Offset? = null,
)

/** One strand: its root, the way it points on screen (radians, y down), its length (m), and its ink. */
internal class Strand(val root: Offset, val angle: Float, val length: Float, val ink: Int)

internal fun groundTexture(outline: List<Offset>, style: TextureStyle, random: Random): GroundTexture {
    val area = polygonArea(outline)
    val mottle = scatterIn(outline, (area * style.mottlePerSquareMetre).toInt().coerceAtLeast(3), random).map {
        Blot(it, style.mottleLargest * (.35f + .65f * random.nextFloat()), random.nextInt(2))
    }
    // On screen y runs down, so a way on the ground (x east, y north) points at (x, -y).
    val centre = style.along?.let { atan2(-it.y, it.x) } ?: (-PI / 2.0).toFloat()
    val strands = scatterIn(outline, (area * style.strandsPerSquareMetre).toInt(), random).map {
        Strand(it, centre + (random.nextFloat() - .5f) * style.spread, style.strandLength * (.5f + .6f * random.nextFloat()), random.nextInt(3))
    }
    return GroundTexture(
        style,
        CellGrid(mottle, { it.at }, List(mottle.size) { -1f }),
        CellGrid(strands, { it.root }, List(strands.size) { random.nextFloat() }),
    )
}
