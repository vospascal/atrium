package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/**
 * Rough grassland left to itself, as the Dutch heath and valley references draw it: one dry olive
 * surface mottled in broad soft blotches darker and paler, bare sand showing through in patches, a
 * fine texture of short blades, and a tussock here and there. It reads as land at any zoom without a
 * neighbour to set it off.
 */
internal fun coverRough(outline: List<Offset>, random: Random): CoverDrawing = Rough(roughGround(outline, random))

private class Rough(private val ground: RoughGround) : CoverDrawing {
    override fun DrawScope.draw(look: FeatureLook) = with(ground) { draw(look) }
}

/** The rough ground a rough field is, and a heath lies on: its mottle, sand, blades and tussocks. */
internal class RoughGround(
    private val mottle: CellGrid<Blot>,
    private val sand: CellGrid<Blot>,
    private val blades: CellGrid<GrassBlade>,
    private val tussocks: CellGrid<Pair<Offset, List<Float>>>,
) {
    fun DrawScope.draw(look: FeatureLook) {
        val palette = look.palette
        drawRect(palette.rough[0])
        mottle.forEachVisible(this, look, MottleLargest) { drawBlot(it, if (it.tone == 0) palette.rough[1] else palette.rough[2], .45f, look) }
        sand.forEachVisible(this, look, SandLargest) { drawBlot(it, palette.rough[3], .85f, look) }
        val width = markWidth(look, .025f)
        blades.forEachVisible(this, look, BladeLength) { blade ->
            val from = look.screen(blade.root)
            val long = maxOf(look.pixels(blade.length), look.density * 1.5f)
            val ink = (if (blade.dark) palette.rough[4] else palette.rough[6]).copy(alpha = if (blade.dark) .55f else .7f)
            drawLine(ink, from, Offset(from.x + cos(blade.angle) * long, from.y + sin(blade.angle) * long), strokeWidth = width, cap = StrokeCap.Round)
        }
        val tussockWidth = markWidth(look, .03f)
        val tussockLength = maxOf(look.pixels(TussockLength), look.density * 2.5f)
        tussocks.forEachVisible(this, look, TussockLength) { (root, angles) ->
            val from = look.screen(root)
            for (angle in angles) drawLine(palette.rough[4].copy(alpha = .8f), from, Offset(from.x + cos(angle) * tussockLength, from.y + sin(angle) * tussockLength), strokeWidth = tussockWidth, cap = StrokeCap.Round)
        }
    }
}

/** A soft round blot of colour on the ground, [radius] metres, fading out to its edge; [tone] picks its colour. */
internal class Blot(val at: Offset, val radius: Float, val tone: Int)

/** One short blade of grass: its root, the way it leans, its length (m), and whether it is in shade. */
internal class GrassBlade(val root: Offset, val angle: Float, val length: Float, val dark: Boolean)

/** [blot] as a radial wash of [colour], strongest ([strength]) in its middle and gone at its rim. */
internal fun DrawScope.drawBlot(blot: Blot, colour: Color, strength: Float, look: FeatureLook) {
    val at = look.screen(blot.at)
    val radius = look.pixels(blot.radius)
    if (radius < .5f) return
    drawCircle(Brush.radialGradient(listOf(colour.copy(alpha = strength), colour.copy(alpha = strength * .5f), colour.copy(alpha = 0f)), at, radius), radius, at)
}

internal fun roughGround(outline: List<Offset>, random: Random): RoughGround {
    val area = polygonArea(outline)
    val mottle = scatterIn(outline, (area * MottlePerSquareMetre).toInt().coerceAtLeast(3), random).map {
        Blot(it, MottleLargest * (.35f + .65f * random.nextFloat()), random.nextInt(2))
    }
    // Sand shows in patches: a few blots crowded together, not one round hole.
    val sand = scatterIn(outline, (area * SandPatchesPerSquareMetre).toInt().coerceAtLeast(1), random).flatMap { middle ->
        List(3 + random.nextInt(4)) {
            Blot(middle + Offset(random.nextFloat() - .5f, random.nextFloat() - .5f) * (SandLargest * 1.6f), SandLargest * (.35f + .65f * random.nextFloat()), 0)
        }
    }
    val blades = scatterIn(outline, (area * BladesPerSquareMetre).toInt(), random).map {
        GrassBlade(it, (-PI / 2.0).toFloat() + (random.nextFloat() - .5f) * 1.6f, BladeLength * (.5f + .5f * random.nextFloat()), random.nextBoolean())
    }
    val tussocks = scatterIn(outline, (area * TussocksPerSquareMetre).toInt(), random).map { root ->
        root to List(4 + random.nextInt(4)) { (-PI / 2.0).toFloat() + (random.nextFloat() - .5f) * 2.4f }
    }
    fun <T> grid(items: List<T>, at: (T) -> Offset) = CellGrid(items, at, List(items.size) { random.nextFloat() })
    return RoughGround(grid(mottle) { it.at }, grid(sand) { it.at }, grid(blades) { it.root }, grid(tussocks) { it.first })
}

/** Broad blotches of darker and paler grass (m², and the widest radius in metres). */
private const val MottlePerSquareMetre = .06f
private const val MottleLargest = 4.5f
/** Patches of bare sand (m²), and the widest blot of one (m). */
private const val SandPatchesPerSquareMetre = .006f
private const val SandLargest = 2.2f
/** The fine texture: short blades (m²) and their length (m). */
private const val BladesPerSquareMetre = 4f
private const val BladeLength = .3f
/** Tussocks of coarser grass (m²) and their blades' length (m). */
private const val TussocksPerSquareMetre = .12f
private const val TussockLength = .35f
