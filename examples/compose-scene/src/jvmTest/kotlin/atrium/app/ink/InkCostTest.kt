package atrium.app.ink

import androidx.compose.ui.graphics.Color
import kotlin.math.PI
import kotlin.math.ceil
import kotlin.math.max
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * What drawing a sound layer by layer costs the ink. Each plume is a spring the water solver
 * splats into the velocity and dye grids every step, so four plumes for one sound do four times
 * that sound's spring work; the grid work (advection, pressure) is the same however many plumes
 * there are. This times a step of Zen 2 (the veil and the ribbon, as [InkField] builds them for a
 * desktop window 1200 dp wide) with each sound as one plume, as before, and with its layers as
 * plumes, and prints both. The layers of a wind take turns at its inlets ([Plume.turn]), so a
 * wind drawn layer by layer adds no springs.
 */
class InkCostTest {
    private fun waters(): List<InkFluid> {
        // A 1200 × 800 dp window at twice the pixels, as InkField sizes its water.
        val width = 2400f
        val height = 1600f
        return InkStyle.Layered.layers.map { layer ->
            val cell = InkFluid.cellSize(width, height, layer.cellsAcross)
            InkFluid(
                columns = ceil(width / cell).toInt(),
                rows = ceil(height / cell).toInt(),
                listenerX = width / 2f / cell,
                listenerY = height * .42f / cell,
                reach = max(width, height) * .72f / cell,
                detail = layer.dyeDetail(1200f, layer.cellsAcross),
                layer = layer,
            )
        }
    }

    /** The median time of a step of every water with [plumes], after the JIT has warmed up (ms). */
    private fun stepCost(plumes: List<Plume>): Double {
        val waters = waters()
        val bands = waters.associateWith { water -> plumes.map { it.forBand(InkStyle.Layered.layers[waters.indexOf(water)].band) } }
        val times = mutableListOf<Long>()
        repeat(240) { step ->
            val started = System.nanoTime()
            for (water in waters) water.step(bands.getValue(water), 1f / 60)
            if (step >= 120) times += System.nanoTime() - started
        }
        times.sort()
        return times[times.size / 2] / 1e6
    }

    private fun plume(direction: Float, strength: Float = .8f, extent: PlumeExtent = PlumeExtent.Point, share: Float = 1f, turn: Int = 0, turns: Int = 1) =
        Plume(direction, strength, Color(0xFFFF6B35), extent, null, PlumeSignal(strength, .3f, .3f), share, turn, turns)

    @Test
    fun layersCostTheInkLittleMore() {
        // The recipe spread: Calm 2, Air and Rumble as three plumes; then Calm 2 as its four layers, three of them
        // placed apart, each placed one releasing its own ink in full, as inksFor gives them.
        val recipeBefore = listOf(plume(-PI.toFloat() / 2), plume(-PI.toFloat() / 2, .3f), plume(-PI.toFloat() / 2, .4f))
        val recipeAfter = listOf(
            plume(-PI.toFloat() / 2, .75f), plume(-PI.toFloat() / 2, .66f),
            plume(-2.4981f, .73f), plume(.4636f, .47f),
            plume(-PI.toFloat() / 2, .3f), plume(-PI.toFloat() / 2, .4f),
        )
        // A busy scene: eight point sounds of five layers each, every layer heard where its sound is.
        val busyBefore = List(8) { plume(it * PI.toFloat() / 4) }
        val busyAfter = List(40) { plume((it / 5) * PI.toFloat() / 4, .65f, share = .2f, turn = it % 5, turns = 5) }
        // Four winds from an arc, five layers each, sharing their wind's five inlets as inksFor has them.
        val windsBefore = List(4) { plume(it * PI.toFloat() / 2, extent = PlumeExtent.Fan) }
        val windsAfter = List(20) { plume((it / 5) * PI.toFloat() / 2, .65f, PlumeExtent.Fan, .2f, turn = it % 5, turns = 5) }

        val costs = listOf(
            Triple("recipe spread, 3 → 6 plumes", stepCost(recipeBefore), stepCost(recipeAfter)),
            Triple("eight sounds of five layers, 8 → 40 plumes", stepCost(busyBefore), stepCost(busyAfter)),
            Triple("four winds of five layers, 4 → 20 plumes sharing 20 inlets", stepCost(windsBefore), stepCost(windsAfter)),
        )
        for ((name, before, after) in costs) {
            println("ink step, Zen 2 at 1200 dp, $name: ${"%.2f".format(before)} ms before, ${"%.2f".format(after)} ms after")
        }
        // A frame at 60 Hz has 16.7 ms; the recipe must stay well inside it.
        val (_, _, recipe) = costs.first()
        assertTrue(recipe < 12.0, "a Zen 2 step of the recipe drawn layer by layer takes $recipe ms")
    }
}
