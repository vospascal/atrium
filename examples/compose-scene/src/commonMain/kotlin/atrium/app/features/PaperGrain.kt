package atrium.app.features

import androidx.compose.ui.graphics.Brush
import atrium.app.ink.brushOf
import atrium.app.ui.PlanPalette
import org.jetbrains.skia.FilterMipmap
import org.jetbrains.skia.FilterMode
import org.jetbrains.skia.FilterTileMode
import org.jetbrains.skia.MipmapMode
import org.jetbrains.skia.Paint
import org.jetbrains.skia.RuntimeEffect
import org.jetbrains.skia.RuntimeShaderBuilder
import org.jetbrains.skia.Surface
import org.jetbrains.skia.impl.use as useSkia
import kotlin.math.roundToInt

/**
 * The paper under the washes: a soft warm mottling a few centimetres across and a fine grain of
 * specks with the faintest fibres, laid over the feature layer so the greens and blues take the
 * paper's tooth. Procedural: a Skia runtime shader (as the ink uses) paints one tile once, seamless
 * because every noise it uses wraps at the tile's edge, and the layer repeats that tile. The shader
 * itself ran at every frame at first, and in software cost 90 ms of a 95 ms frame; a tile costs one
 * blit. The tile is [TileDp] dp square, so a pixel grid of any density is whole cells of the noise.
 */
private const val PaperSksl = """
uniform float scale;   // pixels per dp
uniform float3 warm;   // the mottling's colour
uniform float3 speck;  // the grain's colour

float hash(float2 p) {
    p = fract(p * float2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

// Value noise that repeats every `period` cells.
float noise(float2 p, float2 period) {
    float2 i = floor(p);
    float2 f = fract(p);
    float2 s = f * f * (3.0 - 2.0 * f);
    float a = hash(mod(i, period));
    float b = hash(mod(i + float2(1.0, 0.0), period));
    float c = hash(mod(i + float2(0.0, 1.0), period));
    float d = hash(mod(i + float2(1.0, 1.0), period));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

float fbm(float2 p, float2 period) {
    float sum = 0.0;
    float amplitude = 0.5;
    for (int octave = 0; octave < 3; octave++) {
        sum += amplitude * noise(p, period);
        p = p * 2.0 + float2(17.0, 9.0);
        period = period * 2.0;
        amplitude *= 0.5;
    }
    return sum;
}

half4 main(float2 fragCoord) {
    float2 p = fragCoord / scale;
    float blotch = fbm(p / 36.0 + float2(3.0, 1.0), float2(12.0, 12.0));
    float warmth = smoothstep(0.38, 0.72, blotch) * 0.11;
    float fibre = noise(p * float2(1.0, 0.25), float2(432.0, 108.0));
    float grain = hash(mod(floor(p * 1.5), float2(648.0, 648.0)));
    float flecks = smoothstep(0.90, 1.0, grain) * 0.08 + fibre * 0.018;
    float3 colour = warm * warmth + speck * flecks;
    return half4(half3(colour), half(warmth + flecks));
}
"""

/** The tile's side (dp): 12 cells of the mottling, 432 of the grain's lattice. */
private const val TileDp = 432

private val PaperEffect: RuntimeEffect by lazy { RuntimeEffect.makeForShader(PaperSksl) }

private val Smooth = FilterMipmap(FilterMode.LINEAR, MipmapMode.NONE)

/** The paper grain as a brush for one theme's [palette] on a screen with [density] pixels to the dp: one tile painted now, repeated. */
internal fun paperGrain(palette: PlanPalette, density: Float): Brush {
    val side = (TileDp * density).roundToInt().coerceAtLeast(1)
    val painted = RuntimeShaderBuilder(PaperEffect).useSkia { builder ->
        builder.uniform("scale", side / TileDp.toFloat())
        builder.uniform("warm", palette.paperWarm.red, palette.paperWarm.green, palette.paperWarm.blue)
        builder.uniform("speck", palette.paperSpeck.red, palette.paperSpeck.green, palette.paperSpeck.blue)
        builder.makeShader()
    }
    val tile = Surface.makeRasterN32Premul(side, side).useSkia { surface ->
        Paint().useSkia { paint ->
            paint.shader = painted
            surface.canvas.drawPaint(paint)
        }
        surface.makeImageSnapshot()
    }
    return brushOf(tile.makeShader(FilterTileMode.REPEAT, FilterTileMode.REPEAT, Smooth, null))
}

/**
 * Pigment as watercolour lays it: soft blotches where the wash dried unevenly, with granulation
 * (pigment settling into the paper's tooth in specks, thicker in some places than others). Black
 * with varying alpha, so a shape tints it with its own colour ([drawPigment]). Painted once as a
 * tile, as the paper is, and anchored to the ground so it moves with the map, not over it.
 */
private const val PigmentSksl = """
uniform float scale;   // pixels per dp
uniform float cell;    // dp across one blotch
uniform float specks;  // how much granulation: 0 for none

float hash(float2 p) {
    p = fract(p * float2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float noise(float2 p, float2 period) {
    float2 i = floor(p);
    float2 f = fract(p);
    float2 s = f * f * (3.0 - 2.0 * f);
    float a = hash(mod(i, period));
    float b = hash(mod(i + float2(1.0, 0.0), period));
    float c = hash(mod(i + float2(0.0, 1.0), period));
    float d = hash(mod(i + float2(1.0, 1.0), period));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

float fbm(float2 p, float2 period) {
    float sum = 0.0;
    float amplitude = 0.5;
    for (int octave = 0; octave < 4; octave++) {
        sum += amplitude * noise(p, period);
        p = p * 2.0;
        period = period * 2.0;
        amplitude *= 0.5;
    }
    return sum;
}

half4 main(float2 fragCoord) {
    float2 p = fragCoord / scale;
    // Blotches [cell] dp across (twelve to the tile), with the hard-ish rims dried pigment leaves.
    float blotch = fbm(p / cell, float2(12.0, 12.0));
    float wash = smoothstep(0.3, 0.7, blotch);
    float rim = smoothstep(0.02, 0.0, abs(blotch - 0.5)) * 0.35;
    // Granulation: specks in the paper's tooth, gathered where a slower noise is high.
    float gather = smoothstep(0.4, 0.75, fbm(p / 9.0 + float2(7.0, 3.0), float2(26.6667, 26.6667)));
    float speck = step(0.8, hash(mod(floor(p * 1.2), float2(288.0, 288.0)))) * gather * specks;
    float alpha = clamp(wash * 0.45 + rim * 0.5 + speck * 0.6, 0.0, 1.0);
    return half4(0.0, 0.0, 0.0, half(alpha));
}
"""

/** The pigment tile's side (dp): 12 cells of the blotches, a whole number of everything else. */
private const val PigmentTileDp = 240
/** The ground's tile: blotches five times as broad, and no granulation (it would be noise at that size). */
private const val GroundTileDp = 1200

private val PigmentEffect: RuntimeEffect by lazy { RuntimeEffect.makeForShader(PigmentSksl) }

/** The pigment painted once for a screen with [density] pixels to the dp: a stone's or a wash's. */
internal fun pigmentTile(density: Float): org.jetbrains.skia.Image = paintPigment(density, PigmentTileDp, specks = 1f)

/** The ground's broad blotches, painted once, without granulation. */
internal fun groundTile(density: Float): org.jetbrains.skia.Image = paintPigment(density, GroundTileDp, specks = 0f)

private fun paintPigment(density: Float, tileDp: Int, specks: Float): org.jetbrains.skia.Image {
    val side = (tileDp * density).roundToInt().coerceAtLeast(1)
    val painted = RuntimeShaderBuilder(PigmentEffect).useSkia { builder ->
        builder.uniform("scale", side / tileDp.toFloat())
        builder.uniform("cell", tileDp / 12f)
        builder.uniform("specks", specks)
        builder.makeShader()
    }
    return Surface.makeRasterN32Premul(side, side).useSkia { surface ->
        Paint().useSkia { paint ->
            paint.shader = painted
            surface.canvas.drawPaint(paint)
        }
        surface.makeImageSnapshot()
    }
}

/** A pigment [tile] as a brush whose pattern is pinned to [anchor], the screen point of the ground's origin. */
internal fun pigmentBrush(tile: org.jetbrains.skia.Image, anchor: androidx.compose.ui.geometry.Offset): Brush =
    brushOf(tile.makeShader(FilterTileMode.REPEAT, FilterTileMode.REPEAT, Smooth, org.jetbrains.skia.Matrix33.makeTranslate(anchor.x, anchor.y)))
