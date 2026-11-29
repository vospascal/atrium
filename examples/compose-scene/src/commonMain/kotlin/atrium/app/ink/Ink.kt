package atrium.app.ink

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import atrium.app.ui.UnknownSoundColor
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntSize
import atrium.engine.EmitterKind
import atrium.engine.SceneDescription
import atrium.engine.SceneFile
import atrium.engine.SourceDescription
import atrium.engine.SourceSignal
import atrium.engine.Telemetry
import kotlin.math.atan2
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.sin
import kotlin.math.sqrt
import atrium.app.Point
import atrium.app.toPoint

internal enum class PlumeExtent { Point, Fan, Surround }

internal enum class InkBand { Full, Low, High }

internal enum class InkStyle(val layers: List<InkLayer>, val finish: InkFinish = InkFinish.Dye) {
    Layered(listOf(InkLayer.Veil, InkLayer.Ribbon)),
    Smoke(listOf(InkLayer.SmokeVeil, InkLayer.SmokeFold), InkFinish.Smoke),
}

/** The level and frequency balance of a plume from the current audio window. */
internal data class PlumeSignal(val strength: Float, val lowShare: Float, val highShare: Float) {
    /** Bass-heavy to treble-heavy, with midrange and balanced sounds in the middle. */
    val frequencyBalance: Float get() = (highShare - lowShare).coerceIn(-1f, 1f)
}

/**
 * One sound drawn as ink: it flows toward the listener and becomes denser
 * as the sound gets louder.
 *
 * @property direction Screen angle in radians: 0 is right, +π/2 is down.
 * @property strength 0 (silent or muted) to 1 (loud).
 * @property share How much of its sound's ink and water it releases: 1 for a sound drawn as one
 *   plume and for a layer with a place of its own; for the layers heard where their sound is, each
 *   one's share of their amplitude, so together they release what the sound did as one plume.
 * @property turn With [turns], for layers that share their sound's inlets: a fan or a surround
 *   has several, and of [turns] layers sharing them this one releases from every [turns]-th,
 *   starting at the [turn]-th, so the layers of a wind cost the water what the wind did.
 */
internal data class Plume(
    val direction: Float,
    val strength: Float,
    val color: Color,
    val extent: PlumeExtent = PlumeExtent.Point,
    val beamHalfAngle: Float? = null,
    val signal: PlumeSignal? = null,
    val share: Float = 1f,
    val turn: Int = 0,
    val turns: Int = 1,
) {
    /**
     * Whether it releases from inlet [part] of the [parts] its shape has: every one, or its turn
     * of them; with more layers than inlets, each layer has one, shared.
     */
    fun releasesFrom(part: Int, parts: Int): Boolean =
        if (turns <= parts) part % turns == turn % turns else part == turn % parts

    fun forBand(band: InkBand): Plume {
        if (strength <= 0f) return this
        val measured = signal ?: return this
        val bandShare = when (band) {
            InkBand.Full -> return copy(strength = measured.strength)
            InkBand.Low -> measured.lowShare
            InkBand.High -> measured.highShare
        }
        val midShare = (1f - measured.lowShare - measured.highShare).coerceAtLeast(0f)
        val share = bandShare + midShare * .5f
        // Keep both layers present, then let the measured bands steer which one dominates.
        val emphasis = (.28f + .82f * sqrt(share.coerceIn(0f, 1f))).coerceAtMost(1f)
        return copy(strength = measured.strength * emphasis)
    }
}

/**
 * When set, every plume is drawn in this one color instead of its own:
 * monochrome ink, black on a light backdrop or white on a dark one.
 */
internal val LocalInkTint = staticCompositionLocalOf<Color?> { null }

/** How dense a plume is before its sound reports a level. */
internal const val RestingStrength = .7f

/** Heard levels (dB SPL) mapped to the faintest and the densest ink. */
private const val QuietLevel = 20f
private const val LoudLevel = 65f
private const val FaintestInk = .06f

/**
 * A sound as the player draws it: its [name], where it is ([offset] from the listener, z its
 * height above the listener), its own [plume], and, when it has layers and the scene plays,
 * each of its [layers] drawn on its own.
 */
internal data class SoundInk(val name: String, val offset: Point, val plume: Plume, val layers: List<LayerInk> = emptyList()) {
    /** What it releases into the water: one plume a layer when it is drawn layer by layer, else its own. */
    val plumes: List<Plume> get() = if (layers.isEmpty()) listOf(plume) else layers.map { it.plume }
}

/**
 * One layer of a sound as the player draws it: at its sound's place, or at its own when it is
 * [placed] apart ([offset] from the listener, as [SoundInk.offset]), in its own colour.
 */
internal data class LayerInk(val name: String, val offset: Point, val placed: Boolean, val plume: Plume)

/**
 * The plumes for [scene]: every plume of [inksFor], a sound's layers one by one where it is
 * drawn layer by layer.
 */
internal fun plumesFor(scene: SceneFile, description: SceneDescription?, telemetry: Telemetry?): List<Plume> =
    inksFor(scene, description, telemetry).flatMap { it.plumes }

/**
 * The sounds of [scene] as ink. Pass [description] and [telemetry] only while that scene plays.
 * Then there is one per sound the scene has now, in the order of the description, which differs
 * from the file once a sound has been added or removed; each is where its sound is and as dense
 * as it is heard, and a sound with layers is drawn layer by layer ([layerInks]). Without them
 * each sound of the file rests at its starting direction, as one plume.
 */
internal fun inksFor(scene: SceneFile, description: SceneDescription?, telemetry: Telemetry?): List<SoundInk> {
    if (description == null) {
        return scene.sounds.map { sound ->
            val offset = sound.offsetFromListener.toPoint()
            SoundInk(sound.name, offset, Plume(screenDirection(offset), RestingStrength, parseColor(sound.color), PlumeExtent.Point, null, null))
        }
    }
    val listener = description.listener
    return description.sources.map { built ->
        val live = telemetry?.sources?.firstOrNull { it.sound == built.id }
        val at = live?.position ?: built.position
        val offset = Point(at.x - listener.x, at.y - listener.y, at.z - listener.z)
        val strength = when {
            telemetry != null && live == null -> 0f
            live == null -> RestingStrength
            live.muted -> 0f
            else -> inkStrength(built.spl + live.gainDb)
        }
        val extent = when {
            built.emitterKind != EmitterKind.FIELD -> PlumeExtent.Point
            offset.hasGroundBearing() -> PlumeExtent.Fan
            else -> PlumeExtent.Surround
        }
        val signal = live?.signal
        val plume = Plume(
            screenDirection(offset), strength, parseColor(built.color), extent, built.beamHalfAngle,
            signal?.let { PlumeSignal(signalStrength(built.spl + live.gainDb, it.relativeRms), it.lowShare, it.highShare) },
        )
        // The level heard (dB SPL at the listener), or null when nothing is: muted, or not playing.
        val heard = live?.takeIf { !it.muted }?.let { built.spl + it.gainDb }
        SoundInk(built.name, offset, plume, layerInks(built, offset, plume, heard, signal))
    }
}

/**
 * The layers of [built] as ink, given its own [plume] at [offset] from the listener, the level it
 * is [heard] at (null when muted or not playing) and its measured [signal]. Each layer is in its
 * own colour, at its sound's place or at its own when placed apart (then a point, as the engine
 * hears it, even for an ambient sound), and drawn so that a layer that is heard is seen:
 *
 * - its share of the power is p = (layer RMS / sound RMS)², from `layerRms` against `relativeRms`
 *   on the same scale; before the engine has measured the sound, the layers heard share it evenly;
 * - it is drawn as if heard at the sound's level + 5·log10 p (dB SPL), half its distance in dB
 *   from the whole (10·log10 of its share of the amplitude, √p), through the sound's own formula
 *   ([inkStrength], and [signalStrength] for its measured density, at an RMS of
 *   `relativeRms`·p^¼): a layer 30 dB under its sound is drawn 15 dB under, so quiet layers are
 *   seen and a louder one still reads louder; a layer holding all of it (p = 1) draws exactly as
 *   the sound did as one plume;
 * - a layer muted, or left out because another is soloed, or silent (p = 0) draws nothing;
 * - a layer that is not heard is not seen: from 24 dB under its sound (p = 0.004) it fades, and
 *   36 dB under (p = 0.00025) it is gone ([seenShare]). Halving the dB alone drew a layer 40 dB
 *   under at a third of its sound's density, so the pings' ink ran on while only the chords
 *   sounded. Calm 2's swoosh peaks 24 dB under: drawn in full;
 * - its [Plume.share]: a layer with a place of its own releases its own ink in full (its strength
 *   carries its level); the layers heard at their sound's place share the sound's ink by
 *   amplitude, √p over the sum of √p of the audible ones among them, so together they release what
 *   the one plume did and none is starved;
 * - the layers heard at their sound's place take turns at its inlets ([Plume.turn]): a wind of
 *   five layers drawn from all round has as many springs in the water as the wind had.
 *
 * None for a sound of one stream.
 */
internal fun layerInks(built: SourceDescription, offset: Point, plume: Plume, heard: Float?, signal: SourceSignal?): List<LayerInk> {
    val layers = built.layers
    if (layers.isEmpty()) return emptyList()
    val soloed = layers.any { it.solo }
    val audible = layers.map { if (soloed) it.solo else !it.mute }
    val measured = signal?.takeIf { it.layerRms.size == layers.size }
    val evenPower = 1f / audible.count { it }.coerceAtLeast(1)
    val powers = layers.indices.map { index ->
        when {
            !audible[index] -> 0f
            measured == null -> evenPower
            measured.relativeRms <= 0f -> 0f
            else -> (measured.layerRms[index] / measured.relativeRms).let { it * it }.coerceIn(0f, 1f)
        }
    }
    // The layers heard where their sound is take turns at its inlets, so a wind drawn layer by
    // layer has as many springs in the water as the wind had.
    val sharing = layers.indices.filter { audible[it] && layers[it].offset == null }
    val sharedAmplitude = sharing.sumOf { sqrt(powers[it]).toDouble() }.toFloat()
    return layers.mapIndexed { index, layer ->
        val power = powers[index]
        // Before the engine has measured the sound nothing says a layer is too quiet to see.
        val seen = if (measured == null) 1f else seenShare(power)
        val place = layer.offset
        val at = if (place == null) offset else Point(offset.x + place.x, offset.y + place.y, offset.z + place.z)
        val share = when {
            power <= 0f || seen <= 0f -> 0f
            place != null -> seen
            else -> seen * sqrt(power) / sharedAmplitude
        }
        val strength = when {
            power <= 0f || seen <= 0f -> 0f
            heard == null -> plume.strength
            else -> inkStrength(heard + 5f * log10(power))
        }
        val layerSignal = when {
            power <= 0f || seen <= 0f -> plume.signal?.copy(strength = 0f)
            measured == null || heard == null -> plume.signal
            else -> PlumeSignal(seen * signalStrength(heard, measured.relativeRms * sqrt(sqrt(power))), measured.lowShare, measured.highShare)
        }
        LayerInk(
            layer.name,
            at,
            placed = place != null,
            Plume(
                screenDirection(at),
                strength,
                parseColor(layer.color),
                if (place == null) plume.extent else PlumeExtent.Point,
                plume.beamHalfAngle,
                layerSignal,
                share,
                turn = sharing.indexOf(index).coerceAtLeast(0),
                turns = if (place == null) sharing.size.coerceAtLeast(1) else 1,
            ),
        )
    }
}

/** A layer this far under its sound (dB) is drawn in full; further under, it fades ... */
private const val FullySeenDecibels = -24f

/** ... and this far under it is gone. */
private const val UnseenDecibels = -36f

/**
 * How much of a layer holding the share [power] of its sound's power is seen: all of it down to
 * 24 dB under the sound, none 36 dB under, in a straight line of dB between. A layer that is not
 * heard is not seen.
 */
internal fun seenShare(power: Float): Float {
    if (power <= 0f) return 0f
    return ((10f * log10(power) - UnseenDecibels) / (FullySeenDecibels - UnseenDecibels)).coerceIn(0f, 1f)
}

/** How dense ink is for a sound heard at [level] dB SPL at the listener: faint at 20, dense at 65. */
private fun inkStrength(level: Float): Float = ((level - QuietLevel) / (LoudLevel - QuietLevel)).coerceIn(FaintestInk, 1f)

/** The measured density of a sound heard at [level] whose short-time RMS is [rms] of its calibrated level: 0 in silence. */
private fun signalStrength(level: Float, rms: Float): Float {
    if (rms <= 0f) return 0f
    return ((level + 20f * log10(rms) - QuietLevel) / (LoudLevel - QuietLevel)).coerceIn(0f, 1f)
}

/** World +x is right and +y is north, which is up on screen. */
internal fun screenDirection(offset: Point): Float =
    if (offset.hasGroundBearing()) atan2(-offset.y, offset.x) else 0f

/** `#rrggbb` → color; anything else → a neutral grey. */
internal fun parseColor(hex: String): Color {
    val digits = hex.removePrefix("#")
    val value = digits.takeIf { it.length == 6 }?.toLongOrNull(16) ?: return UnknownSoundColor
    return Color(0xFF000000 or value)
}

/** Where the listener sits on the live field, as a share of its height. */
private const val ListenerHeight = .42f

/**
 * Ink in water for a canvas of [size] pixels: the simulation, its grid
 * scale, and the bytes it is drawn from. [listener] is the listener's
 * position in pixels, [reach] how far out sources sit, in pixels.
 */
private class Water(
    size: IntSize,
    listener: Offset,
    reach: Float,
    cellsAcross: Int,
    val layer: InkLayer = InkLayer.Cover,
    detail: Int = 2,
) {
    val cell = InkFluid.cellSize(size.width.toFloat(), size.height.toFloat(), cellsAcross)
    val fluid = InkFluid(
        columns = ceil(size.width / cell).toInt(),
        rows = ceil(size.height / cell).toInt(),
        listenerX = listener.x / cell,
        listenerY = listener.y / cell,
        reach = reach / cell,
        detail = detail,
        layer = layer,
    )
    val pixels = ByteArray(fluid.dyeColumns * fluid.dyeRows * 4)
}

/**
 * The live ink field: each sound releases simulated pigment on a transparent
 * layer, so the same paint sits on any backdrop.
 * [ring] marks the listener and is the one part that should contrast with
 * the backdrop. A new [flowKey] (another scene) starts from still, clear water.
 */
@Composable
internal fun InkField(
    plumes: List<Plume>,
    ring: Color,
    flowKey: Any,
    modifier: Modifier = Modifier,
    style: InkStyle,
) {
    var canvas by remember { mutableStateOf(IntSize.Zero) }
    val density = LocalDensity.current.density
    val waters = remember(flowKey, canvas, density, style) {
        if (canvas.width == 0 || canvas.height == 0) {
            emptyList()
        } else {
            val listener = Offset(canvas.width / 2f, canvas.height * ListenerHeight)
            val reach = max(canvas.width, canvas.height) * .72f
            val longSideDp = max(canvas.width, canvas.height) / density
            style.layers.map { layer ->
                Water(
                    canvas, listener, reach, cellsAcross = layer.cellsAcross, layer = layer,
                    detail = layer.dyeDetail(longSideDp, layer.cellsAcross),
                )
            }
        }
    }
    val layers = remember(plumes, style) {
        style.layers.associateWith { layer -> plumes.map { it.forBand(layer.band) } }
    }
    val latest by rememberUpdatedState(layers)
    val seconds by produceState(0f, waters) {
        val start = withFrameMillis { it }
        var last = start
        while (true) {
            withFrameMillis { now ->
                val elapsed = ((now - last) / 1000f).coerceAtMost(InkFluid.MaxStep)
                for (water in waters) water.fluid.step(latest[water.layer].orEmpty(), elapsed * water.layer.speed)
                last = now
                value = (now - start) / 1000f
            }
        }
    }
    val tint = LocalInkTint.current
    Canvas(modifier.onSizeChanged { canvas = it }) {
        if (waters.isEmpty()) return@Canvas
        for (water in waters) {
            drawInk(
                water.fluid, water.pixels, water.cell, seconds * water.layer.speed, tint, water.layer.opacity,
                finish = style.finish,
            )
        }
        drawListener(Offset(size.width / 2, size.height * ListenerHeight), seconds, ring)
    }
}

/**
 * A still of a scene's ink, for covers: its sounds left flowing for a few
 * seconds from clear water. The listener point moves away from where the
 * sounds lean, so a scene whose sounds all lie one way still fills its
 * square.
 */
@Composable
internal fun InkStill(plumes: List<Plume>, modifier: Modifier = Modifier) {
    val tint = LocalInkTint.current
    var canvas by remember { mutableStateOf(IntSize.Zero) }
    val still = remember(plumes, canvas) {
        if (canvas.width == 0 || canvas.height == 0) return@remember null
        val lean = plumes.fold(Offset.Zero) { sum, plume ->
            sum + Offset(cos(plume.direction), sin(plume.direction)) * plume.strength
        } / max(1f, plumes.sumOf { it.strength.toDouble() }.toFloat())
        val middle = Offset(canvas.width / 2f, canvas.height / 2f)
        Water(
            canvas,
            listener = middle - Offset(lean.x * canvas.width, lean.y * canvas.height) * .42f,
            reach = max(canvas.width, canvas.height) * 1.1f,
            cellsAcross = 40,
        ).also { it.fluid.settle(plumes) }
    }
    Canvas(modifier.onSizeChanged { canvas = it }) {
        val current = still ?: return@Canvas
        drawInk(current.fluid, current.pixels, current.cell, 0f, tint)
    }
}

/** Fine rings where the listener is. */
private fun DrawScope.drawListener(center: Offset, seconds: Float, ring: Color) {
    for (index in 0 until 5) {
        val breathe = 1 + .03f * sin(seconds * .8f - index)
        drawCircle(ring, density * (40f + 14f * index) * breathe, center, style = Stroke(width = density * .7f))
    }
}
