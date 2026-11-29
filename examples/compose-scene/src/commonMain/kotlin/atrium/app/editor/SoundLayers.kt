package atrium.app.editor

import atrium.app.ui.AtriumSpace

import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import atrium.app.Point
import atrium.app.bearingLabel
import atrium.app.ink.LocalInkTint
import atrium.app.ink.parseColor
import atrium.app.session.Session
import atrium.app.ui.PaperLevel
import atrium.app.ui.PaperText
import atrium.app.ui.node
import atrium.app.ui.SmallChip
import atrium.engine.Command
import atrium.engine.Position
import atrium.engine.SoundLayer
import atrium.engine.SourceDescription
import kotlin.math.roundToInt

/** The softest and loudest a layer can be set against the layer as its generator makes it (dB): the engine's range. */
internal const val QuietestLayerDb = -60f
internal const val LoudestLayerDb = 12f

/** Where [levelDb] sits along a layer's fader, 0 to 1, evenly in dB. */
internal fun layerFader(levelDb: Float): Float = ((levelDb - QuietestLayerDb) / (LoudestLayerDb - QuietestLayerDb)).coerceIn(0f, 1f)

/** The level a layer's fader at [fraction] of its track sets (dB), to half a dB. */
internal fun layerLevelAt(fraction: Float): Float =
    ((QuietestLayerDb + fraction.coerceIn(0f, 1f) * (LoudestLayerDb - QuietestLayerDb)) * 2f).roundToInt() / 2f

/** A layer's level as its fader shows it: "0 dB", "−6 dB", "+3.5 dB". */
internal fun layerLevelLabel(levelDb: Float): String {
    val rounded = (levelDb * 2f).roundToInt() / 2f
    val magnitude = kotlin.math.abs(rounded)
    val number = if (magnitude == magnitude.roundToInt().toFloat()) "${magnitude.roundToInt()}" else "$magnitude"
    return when {
        rounded > 0f -> "+$number dB"
        rounded < 0f -> "−$number dB"
        else -> "0 dB"
    }
}

/**
 * A sound's layers as faders, each with its solo and mute: 0 dB is the layer as its generator makes
 * it, so a sound with every fader at 0 sounds as it did before. Under each fader, where its sound
 * lets its layers be placed apart, the layer can be given a place of its own or taken back.
 * Nothing for a sound of one stream.
 */
@Composable
internal fun LayersPart(session: Session, sound: SourceDescription) {
    if (sound.layers.isEmpty()) return
    Spacer(Modifier.height(10.dp))
    PaperText("Layers", AtriumType.BodyLarge)
    PaperText(
        if (sound.layersSeparable) "Click a layer in the layers list for its colour." else "Its layers cannot be placed apart yet. Click one in the layers list for its colour.",
        AtriumType.Body,
        AtriumTokens.current.textMuted,
    )
    sound.layers.forEach { layer ->
        LayerFader(session, sound, layer, layer.name, coloured = true)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val offset = layer.offset
            if (offset == null) {
                val apart = firstPlaceApart(sound.layers)
                val can = session.can(Command.LayerPlace(sound.id, layer.key, apart))
                SmallChip("Place apart", enabled = can.enabled, hint = can.reason) { session.placeLayer(sound, layer, apart) }
            } else {
                SmallChip("Back to the sound") { session.placeLayer(sound, layer, null) }
                PaperText(placeInShort(offset), AtriumType.Caption, AtriumTokens.current.textMuted, singleLine = true)
            }
        }
        // Room before the next layer, so each chip reads as its own layer's.
        Spacer(Modifier.height(10.dp))
    }
    session.layerFailure?.let { PaperText(it, AtriumType.Body, AtriumTokens.current.textMuted, modifier = Modifier.padding(top = 6.dp)) }
}

/**
 * One layer selected alone: what it is and whose, its level, its place, and its colour. Its
 * height above or below its sound is shown and not set here, as a sound's is: a layer keeps it
 * when it is dragged on the map.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun LayerInspector(session: Session, sound: SourceDescription, layer: SoundLayer) {
    val ink = LocalInkTint.current ?: parseColor(layer.color)
    Row(Modifier.padding(top = AtriumSpace.SectionGap), verticalAlignment = Alignment.CenterVertically) {
        Canvas(Modifier.size(14.dp)) { drawCircle(ink) }
        Spacer(Modifier.width(10.dp))
        PaperText(layer.name, AtriumType.Name, weight = FontWeight.Bold)
    }
    PaperText("A layer of ${sound.name}.", AtriumType.Body, AtriumTokens.current.textMuted)

    Part("Sound")
    LayerFader(session, sound, layer, "Level", coloured = false)

    Part("Place")
    val offset = layer.offset
    when {
        !sound.layersSeparable -> {
            PaperText("The layers of ${sound.name} cannot be placed apart yet: it is heard where its sound is.", AtriumType.Body, AtriumTokens.current.textMuted)
            Spacer(Modifier.height(8.dp))
            val can = session.can(Command.LayerPlace(sound.id, layer.key, firstPlaceApart(sound.layers)))
            ToolButton("Place apart", enabled = can.enabled, hint = can.reason) {}
        }
        offset == null -> {
            PaperText("Where its sound is", AtriumType.BodyLarge)
            PaperText("Place apart gives it a place of its own a metre from its sound; drag it on the map from there.", AtriumType.Body, AtriumTokens.current.textMuted)
            Spacer(Modifier.height(8.dp))
            val apart = firstPlaceApart(sound.layers)
            val can = session.can(Command.LayerPlace(sound.id, layer.key, apart))
            ToolButton("Place apart", enabled = can.enabled, hint = can.reason) { session.placeLayer(sound, layer, apart) }
        }
        else -> {
            PaperText(fromItsSound(offset), AtriumType.BodyLarge)
            PaperText(heightFromItsSound(offset.z), AtriumType.Body, AtriumTokens.current.textMuted)
            PaperText("It moves with its sound. Drag it on the map, or nudge it with the arrow keys, to move it alone.", AtriumType.Body, AtriumTokens.current.textMuted)
            Spacer(Modifier.height(8.dp))
            ToolButton("Back to the sound") { session.placeLayer(sound, layer, null) }
        }
    }
    session.layerFailure?.let { PaperText(it, AtriumType.Body, AtriumTokens.current.textMuted, modifier = Modifier.padding(top = 6.dp)) }

    Part("Colour")
    val ring = AtriumTokens.current.text
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        LayerColors.forEach { color ->
            val chosen = swatchChosen(layer, color)
            Canvas(Modifier.size(20.dp).clickable(role = Role.RadioButton) { session.colorLayer(sound, layer, color) }.node(name = "Colour $color", selected = chosen)) {
                drawCircle(parseColor(color), size.minDimension / 2f - if (chosen) 3.dp.toPx() else 1.dp.toPx())
                if (chosen) drawCircle(ring, size.minDimension / 2f - .8.dp.toPx(), style = Stroke(1.4.dp.toPx()))
            }
        }
    }
    Spacer(Modifier.height(8.dp))
    SmallChip("Its default colour", selected = !layer.ownColor) { session.colorLayer(sound, layer, null) }
    Spacer(Modifier.height(AtriumSpace.SectionGap))
}

/**
 * "2.1 m · 256° W of its sound": how far a layer placed [offset] from its sound is from it over
 * the ground, and which way; "Over its sound" for one straight above or below it.
 */
internal fun fromItsSound(offset: Position): String =
    if (Point(offset.x, offset.y).groundDistanceTo(Point(0f, 0f)) < SameSpot) "Over its sound" else "${awayLabel(Point(offset.x, offset.y))} of its sound"

/** "2.1 m W · 0.6 m up", "1.5 m up", "On its sound": where a layer placed [offset] from its sound is, in a few words. */
internal fun placeInShort(offset: Position): String {
    val ground = Point(offset.x, offset.y).groundDistanceTo(Point(0f, 0f))
    val parts = listOfNotNull(
        if (ground >= SameSpot) "${oneDecimal(ground)} m ${bearingLabel(Position(offset.x, offset.y, 0f)).substringAfter(' ')}" else null,
        when {
            offset.z >= SameSpot -> "${oneDecimal(offset.z)} m up"
            offset.z <= -SameSpot -> "${oneDecimal(-offset.z)} m down"
            else -> null
        },
    )
    return parts.joinToString(" · ").ifEmpty { "On its sound" }
}

/** Nearer than this a layer counts as on its sound, over the ground or in height (m). */
private const val SameSpot = .05f

/** "0.5 m above its sound", "1.2 m below its sound", or "At its sound's height", for a layer [up] metres above it. */
internal fun heightFromItsSound(up: Float): String = when {
    up >= SameSpot -> "${oneDecimal(up)} m above its sound"
    up <= -SameSpot -> "${oneDecimal(-up)} m below its sound"
    else -> "At its sound's height"
}

/** A layer's fader under [label], with its level, S and M; [coloured] puts its colour in front of the label. */
@Composable
private fun LayerFader(session: Session, sound: SourceDescription, layer: SoundLayer, label: String, coloured: Boolean) {
    val ink = LocalInkTint.current ?: parseColor(layer.color)
    Spacer(Modifier.height(6.dp))
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        if (coloured) Canvas(Modifier.size(8.dp)) { drawCircle(ink) }
        PaperText(label, AtriumType.Body, modifier = Modifier.weight(1f))
        PaperText(layerLevelLabel(layer.levelDb), AtriumType.Caption, AtriumTokens.current.textMuted)
        Spacer(Modifier.width(2.dp))
        SmallChip("S", selected = layer.solo, name = "Solo $label") { session.layer(sound, layer, layer.levelDb, !layer.solo, layer.mute) }
        SmallChip("M", selected = layer.mute, name = "Mute $label") { session.layer(sound, layer, layer.levelDb, layer.solo, !layer.mute) }
    }
    PaperLevel(
        layerFader(layer.levelDb),
        onChange = { session.layer(sound, layer, layerLevelAt(it), layer.solo, layer.mute) },
        // Half a dB an arrow press.
        step = .5f / (LoudestLayerDb - QuietestLayerDb),
        name = "$label level",
        range = QuietestLayerDb..LoudestLayerDb,
        modifier = Modifier.fillMaxWidth(),
    )
}

/**
 * Whether the swatch [color] shows as the colour chosen for [layer]: only when the layer has a
 * colour of its own and it is this one. A default can equal a swatch (a sound's first layer is
 * drawn in its sound's colour), and then "Its default colour" is what was chosen, not the swatch.
 */
internal fun swatchChosen(layer: SoundLayer, color: String): Boolean =
    layer.ownColor && color.equals(layer.color, ignoreCase = true)
