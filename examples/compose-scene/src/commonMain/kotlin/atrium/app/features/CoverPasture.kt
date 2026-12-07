package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.PI
import kotlin.random.Random

/** A grazed pasture: short even grass, mottled, with a few low tufts the stock left. */
internal fun coverPasture(outline: List<Offset>, random: Random): CoverDrawing {
    val ground = groundTexture(outline, TextureStyle(strandsPerSquareMetre = 6f, strandLength = .25f, spread = 1.9f), random)
    val tufts = scatterIn(outline, (polygonArea(outline) * TuftsPerSquareMetre).toInt(), random).flatMap { root ->
        List(4 + random.nextInt(3)) { Strand(root, (-PI / 2.0).toFloat() + (random.nextFloat() - .5f) * 2.2f, TuftLength * (.6f + .5f * random.nextFloat()), 0) }
    }
    return Pasture(ground, CellGrid(tufts, { it.root }, List(tufts.size) { random.nextFloat() }))
}

private class Pasture(private val ground: GroundTexture, private val tufts: CellGrid<Strand>) : CoverDrawing {
    override fun DrawScope.draw(look: FeatureLook) {
        with(ground) { draw(look, look.palette.pasture) }
        val width = markWidth(look, .03f)
        tufts.forEachVisible(this, look, TuftLength) { drawStrand(it, look.palette.pasture[3].copy(alpha = .85f), width, look) }
    }
}

private const val TuftsPerSquareMetre = .3f
private const val TuftLength = .35f
