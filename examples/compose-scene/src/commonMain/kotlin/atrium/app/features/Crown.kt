package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import atrium.app.ui.PlanPalette
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.random.Random

/*
 * A crown as a landscape architect paints one from above: not a disc but many clumps of leaves,
 * dense toward the middle, each tinted by how much it faces the light (from the top left) and
 * drawn at half strength so where they overlap the colour builds up like layers of watercolour.
 * The layout is in units of the crown's radius, y down as on screen, and is made once per crown
 * from its seed.
 */

/** One clump of leaves: a handful of round blobs, with the tone its place in the light gives it. */
internal class Clump(
    /** Its centre from the crown's, in radii, y down. */
    val x: Float,
    val y: Float,
    /** About how big it is, in radii. */
    val size: Float,
    /** 0 in deep shade to 1 in full light: where it lies on the colour ramp. */
    val tone: Float,
    /** Its blobs as `x, y, radius` triples, from the clump's centre, in radii. */
    val blobs: FloatArray,
    /** Whether the light catches it: a small bright dab on its lit edge. */
    val highlight: Boolean,
    /** Where it is in its own sway, so clumps do not move together. */
    val phase: Float,
) {
    /** How far from the crown's centre its farthest blob reaches (radii). */
    val extent: Float
        get() {
            var farthest = 0f
            for (blob in 0 until blobs.size / BlobFloats) {
                val ox = x + blobs[blob * BlobFloats]
                val oy = y + blobs[blob * BlobFloats + 1]
                farthest = max(farthest, sqrt(ox * ox + oy * oy) + blobs[blob * BlobFloats + 2])
            }
            return farthest
        }
}

/** A dark branch seen through a sparse crown, from the middle outward, [width] times a broadleaf's. */
internal class Branch(val angle: Float, val length: Float, val width: Float = 1f)

/** A crown's clumps from shade to light, so the light ones are drawn last and lie on top. */
internal class CrownLayout(val clumps: List<Clump>, val branches: List<Branch>)

private const val BlobFloats = 3

/** How far from the middle a clump's centre can lie (radii). */
internal const val ClumpReach = .82f
private const val ClumpSkew = .6f
private const val ClumpSmallest = .055f
private const val ClumpLargest = .15f
private const val BlobsPerClump = 5
private const val SparseShare = .45f
private const val SparseBranches = 5
private const val HighlightFrom = .75f
private const val TwoPi = (2.0 * PI).toFloat()

/** About a third of trees, chosen by seed, are sparse: fewer clumps and the branches show through. */
internal fun isSparse(seed: ULong): Boolean = seed % 3uL == 0uL

/**
 * How much a clump at ([x], [y]) radii from the middle of its crown faces the light, as a tone from
 * 0 to 1, with [jitter] (0 to 1) of the paint's own variation added. The light comes from the top
 * left, so a clump there is lit, and one at the bottom right is in its own crown's shade.
 */
internal fun toneOf(x: Float, y: Float, jitter: Float): Float {
    val lit = (-x - y) / (ClumpReach * 1.72f)
    return ((lit + 1f) / 2f * .85f + jitter * .25f).coerceIn(0f, 1f)
}

/**
 * Where the clumps of a crown are, from its [seed]: [clumpCount] of them, fewer when it is [sparse].
 * [smallest] and [largest] bound a clump's size and [skew] how they crowd the middle (below 1 they
 * crowd it less), both in radii: a birch's crown is small leaves spread evenly.
 */
internal fun layoutCrown(
    seed: ULong,
    clumpCount: Int,
    sparse: Boolean,
    smallest: Float = ClumpSmallest,
    largest: Float = ClumpLargest,
    skew: Float = ClumpSkew,
): CrownLayout {
    val random = Random(seed.toLong())
    val count = if (sparse) (clumpCount * SparseShare).roundToInt() else clumpCount
    val clumps = List(count) {
        val angle = random.nextFloat() * TwoPi
        val distance = ClumpReach * random.nextFloat().pow(skew)
        val x = cos(angle) * distance
        val y = sin(angle) * distance
        val size = smallest + random.nextFloat() * (largest - smallest)
        val tone = toneOf(x, y, random.nextFloat())
        clumpOf(x, y, size, tone, random)
    }.sortedBy { it.tone }
    val branches = if (sparse) List(SparseBranches) { Branch(random.nextFloat() * TwoPi, .5f + .4f * random.nextFloat()) } else emptyList()
    return CrownLayout(clumps, branches)
}

/** A clump at ([x], [y]) radii of [size], its blobs drawn from [random]. */
internal fun clumpOf(x: Float, y: Float, size: Float, tone: Float, random: Random): Clump {
    val blobs = FloatArray(BlobsPerClump * BlobFloats)
    for (blob in 0 until BlobsPerClump) {
        val around = random.nextFloat() * TwoPi
        val out = size * .6f * sqrt(random.nextFloat())
        blobs[blob * BlobFloats] = cos(around) * out
        blobs[blob * BlobFloats + 1] = sin(around) * out
        blobs[blob * BlobFloats + 2] = size * (.35f + .4f * random.nextFloat())
    }
    return Clump(x, y, size, tone, blobs, tone > HighlightFrom, random.nextFloat() * TwoPi)
}

/** A crown standing at [centre] metres with [radius] metres, and where it is in the wind's sway. */
internal class PlacedCrown(val centre: Offset, val radius: Float, val layout: CrownLayout, val phase: Float)

/**
 * Crowns: a tree's or bush's one, a hedge's row of small ones, a wood's many. [ramp] picks the greens
 * from the palette; a wood has a soft [wash] of green under its crowns.
 */
internal class CrownShape(
    private val crowns: List<PlacedCrown>,
    private val ramp: (PlanPalette) -> List<Color>,
    override val order: Int,
    private val wash: List<Offset>? = null,
    /** The band round a wood's edge where the grass grows rank in its shade; null for one without. */
    private val verge: List<Offset>? = null,
    /**
     * The crowns whose lusher grass and shadow show: a wood's edge. In its middle both fall under
     * the neighbouring crowns (shadows are drawn before any crown), so they are not drawn.
     */
    private val edge: List<PlacedCrown> = crowns,
) : FeatureShape {
    override val flat = false
    override val bounds = Bounds(
        crowns.minOf { it.centre.x - it.radius }, crowns.minOf { it.centre.y - it.radius },
        crowns.maxOf { it.centre.x + it.radius }, crowns.maxOf { it.centre.y + it.radius },
    )

    override fun DrawScope.drawFootprint(look: FeatureLook) {
        // Under a crown the grass grows lusher and darker, out past the drip line: each clump's circle
        // grown, joined into one shape per band (a path fills its union once), a wide faint band and
        // a nearer stronger one, so the crown rises out of a green it shares with the ground.
        val ink = look.palette.undergrowth
        for ((grow, alpha) in UndergrowthBands) {
            val band = Path()
            for (crown in edge) {
                if (!onCanvas(crown, look, UndergrowthMargin + crown.radius)) continue
                val radius = look.pixels(crown.radius)
                val middle = look.screen(crown.centre)
                for (clump in crown.layout.clumps) {
                    val at = Offset(middle.x + clump.x * radius * grow, middle.y + clump.y * radius * grow)
                    val size = clump.size * radius * grow + look.pixels(UndergrowthMargin * (grow - 1f))
                    band.addOval(Rect(at.x - size, at.y - size, at.x + size, at.y + size))
                }
            }
            drawPath(band, ink.copy(alpha = alpha))
            drawPigment(band, ink, alpha, look)
        }
    }

    override fun DrawScope.drawShadow(look: FeatureLook) {
        if (look.daylight < NoSun) return
        // The shadow is longest and clearest in full daylight; as the light falls it shortens and
        // fades out.
        val reach = ShadowLean + (1f - ShadowLean) * look.daylight
        val ink = look.palette.shadow
        for (crown in edge) {
            if (!onCanvas(crown, look, crown.radius)) continue
            val radius = look.pixels(crown.radius)
            val away = look.screen(crown.centre) + crownSway(look, crown, radius) + Offset(ShadowX * radius * reach, ShadowY * radius * reach)
            // The clumps' circles are joined into one shape each (a path fills their union once), so
            // the shadow is an even tone with a soft edge and not a heap of grey discs.
            val soft = Path()
            val core = Path()
            for (clump in crown.layout.clumps) {
                val at = Offset(away.x + clump.x * radius, away.y + clump.y * radius)
                val size = clump.size * radius * ShadowSpread
                core.addOval(Rect(at.x - size, at.y - size, at.x + size, at.y + size))
                val wide = size * ShadowSoftEdge
                soft.addOval(Rect(at.x - wide, at.y - wide, at.x + wide, at.y + wide))
            }
            drawPath(soft, ink.copy(alpha = ShadowSoftAlpha * look.daylight))
            drawPath(core, ink.copy(alpha = ShadowCoreAlpha * look.daylight))
        }
    }

    override fun DrawScope.draw(look: FeatureLook) {
        verge?.let { drawWash(it, look.palette.undergrowth, .4f, 3f, look) }
        wash?.let { drawWash(it, look.palette.woodWash, .26f, 2.4f, look) }
        val greens = ramp(look.palette)
        // A big wood runs off the canvas: only the crowns on it are drawn.
        for (crown in crowns) if (onCanvas(crown, look, 0f)) drawCrown(crown, greens, look)
    }

    private fun DrawScope.onCanvas(crown: PlacedCrown, look: FeatureLook, reach: Float): Boolean {
        val grown = crown.radius + reach
        return visible(Bounds(crown.centre.x - grown, crown.centre.y - grown, crown.centre.x + grown, crown.centre.y + grown), look)
    }

    private fun DrawScope.drawCrown(crown: PlacedCrown, greens: List<Color>, look: FeatureLook) {
        val radius = look.pixels(crown.radius)
        val middle = look.screen(crown.centre) + crownSway(look, crown, radius)
        for (branch in crown.layout.branches) {
            val tip = Offset(middle.x + cos(branch.angle) * branch.length * radius, middle.y + sin(branch.angle) * branch.length * radius)
            val ink = look.palette.branch.copy(alpha = .7f)
            val width = max(radius * .035f * branch.width, look.density * .6f)
            drawLine(ink, middle, tip, strokeWidth = width, cap = StrokeCap.Round)
            val fork = branch.angle + .5f
            val from = Offset(middle.x + cos(branch.angle) * branch.length * radius * .6f, middle.y + sin(branch.angle) * branch.length * radius * .6f)
            drawLine(ink, from, Offset(from.x + cos(fork) * branch.length * radius * .35f, from.y + sin(fork) * branch.length * radius * .35f), strokeWidth = width * .7f, cap = StrokeCap.Round)
        }
        // A crown only a few pixels across has no use for five blobs a clump.
        val blobs = when {
            radius < SmallCrown -> 2
            radius < MediumCrown -> 3
            else -> BlobsPerClump
        }
        val highlightInk = greens.last().copy(alpha = LeafAlpha)
        for (clump in crown.layout.clumps) {
            var x = middle.x + clump.x * radius
            var y = middle.y + clump.y * radius
            if (look.sway > 0f) {
                val shift = ClumpSway * clump.size * radius * look.sway
                x += sin(look.clock * ClumpSwayRate + clump.phase) * shift
                y += cos(look.clock * ClumpSwayRate * .8f + clump.phase * 1.7f) * shift
            }
            val ink = greens.ramp(clump.tone).copy(alpha = LeafAlpha)
            // Pigment pools where a wash dries: the clump's first blob has a darker edge.
            drawCircle(
                greens.ramp(clump.tone - .3f).copy(alpha = RimAlpha),
                clump.blobs[2] * radius,
                Offset(x + clump.blobs[0] * radius, y + clump.blobs[1] * radius),
                style = Stroke(width = max(look.density * .7f, radius * .006f)),
            )
            for (blob in 0 until blobs) {
                drawCircle(
                    ink,
                    clump.blobs[blob * BlobFloats + 2] * radius,
                    Offset(x + clump.blobs[blob * BlobFloats] * radius, y + clump.blobs[blob * BlobFloats + 1] * radius),
                )
            }
            if (clump.highlight && radius >= SmallCrown) {
                drawCircle(highlightInk, clump.size * radius * .3f, Offset(x - clump.size * radius * .25f, y - clump.size * radius * .25f))
            }
        }
    }

    /** How far the whole crown is moved by the wind now (px): along the wind and a little across it, with a phase of its own. */
    private fun crownSway(look: FeatureLook, crown: PlacedCrown, radius: Float): Offset {
        if (look.sway <= 0f) return Offset.Zero
        val amplitude = CrownSway * radius * look.sway
        val along = sin(look.clock * CrownSwayRate + crown.phase)
        val across = cos(look.clock * CrownSwayRate * .7f + crown.phase * 1.3f) * .5f
        val wind = look.windDirection
        return Offset((wind.x * along - wind.y * across) * amplitude, (wind.y * along + wind.x * across) * amplitude)
    }
}

/** What a blob is painted with: half strength, so overlaps build up. */
private const val LeafAlpha = .5f

/** The pooled edge of a clump's first blob. */
private const val RimAlpha = .10f

/** Crowns smaller than this (px of radius) are drawn with fewer blobs a clump. */
private const val SmallCrown = 10f
private const val MediumCrown = 22f

/** The sway of a crown as a whole, in radii at full wind, and of each clump, in clump sizes. */
private const val CrownSway = .04f
private const val ClumpSway = .12f
private const val CrownSwayRate = 1.3f
private const val ClumpSwayRate = 2.1f

/** The shadow lies away from the light by this much of the radius, right and down, in full daylight. */
private const val ShadowX = .32f
private const val ShadowY = .38f

/** How much of its length a shadow keeps as daylight goes (the rest grows with daylight). */
private const val ShadowLean = .35f
/** A shadow is two washes: a wide faint one and, inside it, the core. */
private const val ShadowSoftAlpha = .04f
private const val ShadowCoreAlpha = .055f
private const val ShadowSpread = .9f
private const val ShadowSoftEdge = 1.5f

/** With less daylight than this there is no shadow to draw. */
private const val NoSun = .02f

/** The undergrowth's bands under a crown: how far each grows the clumps, and its alpha. */
private val UndergrowthBands = listOf(1.3f to .17f, 1.12f to .22f)
/** Metres the undergrowth reaches past the clumps for each step of growth, so a small bush still has some. */
private const val UndergrowthMargin = 1.6f
