package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/**
 * Damp grassland: lush mottled grass with tussocks of soft rush all over it, their brown seed heads
 * showing at a few tips, and here and there a small shallow puddle catching the sky.
 */
internal fun coverDamp(outline: List<Offset>, random: Random): CoverDrawing {
    val area = polygonArea(outline)
    val ground = groundTexture(outline, TextureStyle(strandsPerSquareMetre = 6f, strandLength = .28f, spread = 1.9f), random)
    val rushes = ArrayList<Strand>()
    val seeds = ArrayList<Offset>()
    for (root in scatterIn(outline, (area * RushesPerSquareMetre).toInt(), random)) {
        val dark = random.nextInt(2) * 3
        repeat(20 + random.nextInt(12)) {
            val angle = (-PI / 2.0).toFloat() + (random.nextFloat() - .5f) * 2.4f
            val length = RushLength * (.5f + .7f * random.nextFloat())
            val base = root + Offset(random.nextFloat() - .5f, random.nextFloat() - .5f) * .12f
            rushes += Strand(base, angle, length, dark + random.nextInt(2))
            // A seed head part way up a few stems: on the ground, up the screen is north.
            if (random.nextFloat() < .12f) seeds += base + Offset(cos(angle), -sin(angle)) * (length * .8f)
        }
    }
    val puddles = scatterIn(outline, (area * PuddlesPerSquareMetre).toInt(), random).flatMap { middle ->
        List(2 + random.nextInt(2)) { Blot(middle + Offset(random.nextFloat() - .5f, (random.nextFloat() - .5f) * .5f) * .8f, .7f + .7f * random.nextFloat(), 0) }
    }
    return Damp(ground, CellGrid(rushes, { it.root }, List(rushes.size) { random.nextFloat() }), CellGrid(seeds, { it }, List(seeds.size) { random.nextFloat() }), puddles)
}

private class Damp(private val ground: GroundTexture, private val rushes: CellGrid<Strand>, private val seeds: CellGrid<Offset>, private val puddles: List<Blot>) : CoverDrawing {
    override fun DrawScope.draw(look: FeatureLook) {
        val palette = look.palette
        with(ground) { draw(look, palette.dampGround) }
        // A puddle: a few flat overlapping ovals of still water, a soft damp ring round them, a glint.
        for (puddle in puddles) drawBlot(Blot(puddle.at, puddle.radius * 1.6f, 0), palette.dampGround[1], .5f, look)
        for (puddle in puddles) {
            val at = look.screen(puddle.at)
            val width = look.pixels(puddle.radius * 2f)
            drawOval(palette.dampGround[9].copy(alpha = .9f), Offset(at.x - width / 2f, at.y - width * .3f), androidx.compose.ui.geometry.Size(width, width * .6f))
        }
        for (puddle in puddles) {
            val at = look.screen(puddle.at)
            val reach = look.pixels(puddle.radius)
            drawLine(palette.ripple.copy(alpha = .7f), Offset(at.x - reach * .4f, at.y - reach * .1f), Offset(at.x + reach * .1f, at.y - reach * .2f), strokeWidth = markWidth(look, .03f))
        }
        val width = markWidth(look, .032f)
        // Ink 0-1 a light tussock, 3-4 a dark one, each with some darker blades among its own.
        val inks = listOf(palette.dampGround[7], palette.dampGround[3], palette.dampGround[7], palette.dampGround[6], palette.dampGround[3]).map { it.copy(alpha = .9f) }
        rushes.forEachVisible(this, look, RushLength) { drawStrand(it, inks[it.ink], width, look) }
        val dot = maxOf(look.pixels(.04f), look.density * .8f)
        seeds.forEachVisible(this, look, .1f) { drawCircle(palette.dampGround[8], dot, look.screen(it)) }
    }
}

private const val RushesPerSquareMetre = .2f
private const val RushLength = .9f
private const val PuddlesPerSquareMetre = .008f
