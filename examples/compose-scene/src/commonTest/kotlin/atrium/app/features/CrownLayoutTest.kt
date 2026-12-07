package atrium.app.features

import androidx.compose.ui.graphics.Color
import atrium.engine.FeatureDescription
import atrium.engine.Cover
import atrium.engine.Edge
import atrium.engine.FeatureKind
import atrium.engine.FenceStyle
import atrium.engine.TreeForm
import atrium.engine.Position
import kotlin.math.hypot
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/** How a crown is laid out: from its seed alone, inside its radius, with the light on its upper left. */
class CrownLayoutTest {
    private fun positions(layout: CrownLayout) = layout.clumps.map { it.x to it.y }

    @Test
    fun theSameSeedGivesTheSameCrown() {
        val first = layoutCrown(1234uL, 70, sparse = false)
        val second = layoutCrown(1234uL, 70, sparse = false)
        assertEquals(positions(first), positions(second))
        assertEquals(first.clumps.map { it.tone }, second.clumps.map { it.tone })
        assertEquals(first.clumps.map { it.blobs.toList() }, second.clumps.map { it.blobs.toList() })
    }

    @Test
    fun twoSeedsGiveTwoCrowns() {
        assertNotEquals(positions(layoutCrown(1uL, 70, sparse = false)), positions(layoutCrown(2uL, 70, sparse = false)))
    }

    @Test
    fun everyClumpLiesInsideTheCrown() {
        for (seed in 1uL..40uL) {
            for (clump in layoutCrown(seed, 70, sparse = false).clumps) {
                assertTrue(hypot(clump.x, clump.y) <= ClumpReach + 1e-4f, "seed $seed: a clump's centre is ${hypot(clump.x, clump.y)} radii out")
                // Its blobs may reach past that, but never past the crown by more than a clump's size.
                assertTrue(clump.extent <= ClumpReach + .45f, "seed $seed: a clump reaches ${clump.extent} radii")
                assertTrue(clump.size in .055f..(.15f + 1e-4f), "a clump is ${clump.size} radii")
            }
        }
    }

    @Test
    fun clumpsAreDenserTowardTheMiddle() {
        val clumps = (1uL..60uL).flatMap { layoutCrown(it, 70, sparse = false).clumps }
        val inner = clumps.count { hypot(it.x, it.y) < ClumpReach / 2f }
        val outer = clumps.size - inner
        // The inner half of the radius is a quarter of the area but holds a third or more of the clumps.
        assertTrue(inner.toFloat() / clumps.size > .3f, "$inner inner of ${clumps.size}")
        assertTrue(outer > inner / 2, "the rim still has clumps: $outer")
    }

    @Test
    fun clumpsRunFromShadeToLight() {
        val tones = layoutCrown(7uL, 70, sparse = false).clumps.map { it.tone }
        assertEquals(tones.sorted(), tones, "the light ones are drawn last, on top")
    }

    @Test
    fun theLightComesFromTheUpperLeft() {
        // With no paint variation, a place toward the top left is lighter than the middle, and the bottom right darker.
        val lit = toneOf(-.6f, -.6f, 0f)
        val middle = toneOf(0f, 0f, 0f)
        val shade = toneOf(.6f, .6f, 0f)
        assertTrue(lit > middle && middle > shade, "lit $lit, middle $middle, shade $shade")
        // The same distance from the middle across the light's own axis gives the same tone.
        assertEquals(toneOf(.5f, -.5f, 0f), toneOf(-.5f, .5f, 0f), 1e-5f)
        // Looking across the layout, the clumps in the lit half are lighter on average than those in the shade.
        val clumps = (1uL..60uL).flatMap { layoutCrown(it, 70, sparse = false).clumps }
        val litHalf = clumps.filter { it.x + it.y < 0f }.map { it.tone }.average()
        val shadeHalf = clumps.filter { it.x + it.y > 0f }.map { it.tone }.average()
        assertTrue(litHalf > shadeHalf + .2, "lit half $litHalf, shade half $shadeHalf")
    }

    @Test
    fun onlyTheBrightestClumpsGetADab() {
        val clumps = layoutCrown(9uL, 200, sparse = false).clumps
        assertTrue(clumps.any { it.highlight })
        assertTrue(clumps.all { it.highlight == (it.tone > .75f) })
    }

    @Test
    fun aSparseCrownHasFewerClumpsAndShowsBranches() {
        val full = layoutCrown(3uL, 70, sparse = false)
        val sparse = layoutCrown(3uL, 70, sparse = true)
        assertTrue(sparse.clumps.size < full.clumps.size * .6f)
        assertTrue(sparse.branches.isNotEmpty() && full.branches.isEmpty())
    }

    @Test
    fun aThirdOfSeedsAreSparse() {
        val sparse = (0uL until 3000uL).count { isSparse(it) }
        assertEquals(1000, sparse)
        // And the choice follows the seed alone.
        assertEquals(isSparse(42uL), isSparse(42uL))
    }

    @Test
    fun aRampBlendsBetweenItsStops() {
        val stops = listOf(Color(0xFF000000), Color(0xFF808080), Color(0xFFFFFFFF))
        assertEquals(stops.first(), stops.ramp(0f))
        assertEquals(stops.last(), stops.ramp(1f))
        assertEquals(stops[1], stops.ramp(.5f))
        assertEquals(stops.first(), stops.ramp(-3f), "below the ramp is its first stop")
    }

    private fun feature(kind: FeatureKind, seed: ULong, vararg points: Pair<Float, Float>, size: Float = 2f, height: Float = 8f) =
        FeatureDescription(kind.name.lowercase(), "F", kind, points.map { Position(it.first, it.second, 0f) }, size, height, seed, if (kind == FeatureKind.POND || kind == FeatureKind.STREAM) listOf(Edge.BOULDERS) else emptyList(), if (kind == FeatureKind.FIELD) Cover.MEADOW else null, if (kind == FeatureKind.FENCE) FenceStyle.WIRE else null, emptyList(), if (kind == FeatureKind.TREE) TreeForm.BROADLEAF else null)

    /** Each kind the engine can send has a shape, and a shape holds the feature it was laid out for. */
    @Test
    fun everyKindHasAShapeAroundItsPoints() {
        val square = arrayOf(0f to 0f, 10f to 0f, 10f to 10f, 0f to 10f)
        val line = arrayOf(0f to 0f, 10f to 4f, 20f to 0f)
        val features = listOf(
            feature(FeatureKind.TREE, 1uL, 5f to 5f), feature(FeatureKind.BUSH, 1uL, 5f to 5f, size = 1f), feature(FeatureKind.ROCK, 1uL, 5f to 5f, size = 1f),
            feature(FeatureKind.HEDGE, 1uL, *line, size = 1.5f), feature(FeatureKind.FENCE, 1uL, *line, size = .1f),
            feature(FeatureKind.STREAM, 1uL, *line, size = 1f), feature(FeatureKind.PATH, 1uL, *line, size = 1.2f), feature(FeatureKind.POND, 1uL, *square),
            feature(FeatureKind.REEDS, 1uL, *square), feature(FeatureKind.FIELD, 1uL, *square), feature(FeatureKind.WOOD, 1uL, *square),
        )
        assertEquals(FeatureKind.entries.toSet(), features.map { it.kind }.toSet(), "every kind is tried")
        for (feature in features) {
            val bounds = shapeOf(feature).bounds
            val point = feature.points.first()
            assertTrue(bounds.minX <= point.x && point.x <= bounds.maxX && bounds.minY <= point.y && point.y <= bounds.maxY, "${feature.kind} holds its first point: $bounds")
        }
    }

    /** A wood's crowns lie inside its outline, a hedge's along its line: the shape's box is the outline's, a crown more (a hedgerow tree's, for a hedge). */
    @Test
    fun aWoodAndAHedgeStayWhereTheyAreDrawn() {
        val wood = shapeOf(feature(FeatureKind.WOOD, 5uL, 0f to 0f, 20f to 0f, 20f to 20f, 0f to 20f)).bounds
        assertTrue(wood.minX > -6f && wood.maxX < 26f && wood.minY > -6f && wood.maxY < 26f, "$wood")
        val hedge = shapeOf(feature(FeatureKind.HEDGE, 5uL, 0f to 0f, 30f to 0f, size = 1.5f)).bounds
        // Sideways a hedgerow reaches as far as the crown of a tree standing in it (at most 5.4 m).
        assertTrue(hedge.maxX in 30f..32f && hedge.minY > -5.5f && hedge.maxY < 5.5f, "$hedge")
    }

    @Test
    fun theSameFeatureIsLaidOutOnce() {
        val tree = feature(FeatureKind.TREE, 11uL, 5f to 5f)
        val cache = FeatureShapes()
        val first = cache.of(listOf(tree)).single()
        assertTrue(first === cache.of(listOf(tree.copy())).single(), "an equal feature keeps its shape")
        assertTrue(first !== cache.of(listOf(tree.copy(size = 3f))).single(), "a feature that changed is laid out again")
    }

    @Test
    fun waterAndGrassAreDrawnUnderWhatStands() {
        val shapes = FeatureShapes().of(
            listOf(
                feature(FeatureKind.TREE, 1uL, 5f to 5f),
                feature(FeatureKind.POND, 1uL, 0f to 0f, 4f to 0f, 4f to 4f),
                feature(FeatureKind.ROCK, 1uL, 5f to 5f, size = 1f),
                feature(FeatureKind.FIELD, 1uL, 0f to 0f, 4f to 0f, 4f to 4f),
            ),
        ).map { it.feature.kind }
        assertEquals(listOf(FeatureKind.FIELD, FeatureKind.POND, FeatureKind.ROCK, FeatureKind.TREE), shapes)
    }
}
