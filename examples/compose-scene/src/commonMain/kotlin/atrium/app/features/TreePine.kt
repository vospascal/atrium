package atrium.app.features

import androidx.compose.ui.geometry.Offset
import atrium.engine.FeatureDescription
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * A Scots pine from above, as the reference heath maps paint one: not a round dome but a few
 * separate tufts of needles at the ends of bare limbs, dark and blue-green, with the limbs and the
 * ground showing between them. Each tuft is lit on its own top-left side as well as by its place in
 * the crown, so it reads as a tuft and not as part of one disc.
 */
internal fun pineShape(feature: FeatureDescription): FeatureShape {
    val at = feature.points.first()
    val crown = PlacedCrown(Offset(at.x, at.y), feature.size, layoutPine(feature.seed), phaseOf(feature.seed))
    return CrownShape(listOf(crown), { it.pine }, Stacking.Tree)
}

/** A pine's tufts round a short middle one, the limbs reaching out to them. */
internal fun layoutPine(seed: ULong): CrownLayout {
    val random = featureRandom(seed, PinePart)
    val tufts = TuftsFewest + random.nextInt(TuftsMost - TuftsFewest + 1)
    val turn = random.nextFloat() * TwoPi
    val clumps = ArrayList<Clump>()
    val branches = ArrayList<Branch>()
    for (tuft in 0..tufts) {
        // Tuft 0 sits near the middle, over the trunk; the others ring it, not quite evenly.
        val middle = tuft == 0
        val angle = turn + tuft * TwoPi / tufts + (random.nextFloat() - .5f) * .7f
        val distance = if (middle) random.nextFloat() * .12f else TuftNearest + random.nextFloat() * (TuftFarthest - TuftNearest)
        val centre = Offset(cos(angle) * distance, sin(angle) * distance)
        val size = TuftSmallest + random.nextFloat() * (TuftLargest - TuftSmallest)
        if (!middle) branches += Branch(angle, distance, LimbWidth)
        repeat(ClumpsPerTuft + random.nextInt(ClumpsPerTuft / 2)) {
            val around = random.nextFloat() * TwoPi
            val out = size * sqrt(random.nextFloat())
            val local = Offset(cos(around) * out, sin(around) * out)
            val place = centre + local
            val tone = (toneOf(place.x, place.y, random.nextFloat()) + toneOf(local.x / size * ClumpReach, local.y / size * ClumpReach, 0f)) / 2f
            clumps += clumpOf(place.x, place.y, NeedleSmallest + random.nextFloat() * (NeedleLargest - NeedleSmallest), tone, random)
        }
    }
    return CrownLayout(clumps.sortedBy { it.tone }, branches)
}

private const val PinePart = 91
private const val TwoPi = (2.0 * PI).toFloat()
/** The ring of tufts round the middle one: how many, and how far out (radii). */
private const val TuftsFewest = 5
private const val TuftsMost = 8
private const val TuftNearest = .38f
private const val TuftFarthest = .72f
/** A tuft's reach (radii), and the clumps of needles in it, each so big. */
private const val TuftSmallest = .16f
private const val TuftLargest = .26f
private const val ClumpsPerTuft = 18
private const val NeedleSmallest = .06f
private const val NeedleLargest = .11f
/** A pine's limbs are thinner than a broadleaf's branches. */
private const val LimbWidth = .6f
