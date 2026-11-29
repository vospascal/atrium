package atrium.app.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import atrium.app.ui.AtriumMeter
import atrium.app.ui.AtriumSize
import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType
import atrium.app.ui.node
import kotlin.math.roundToInt

/*
 * How loudly one sound reaches the listener, as a vertical bar: lit up to its level, with the
 * peak the engine holds as a line, ruled at the marks of [MeterScale], green below 70 dB SPL, amber to
 * 85 and red above. The level and its ballistics (instant attack, release 20 dB a second, a peak held
 * for 2 s) are the engine's own: telemetry's `level_db` and `peak_held_db`. This only draws them.
 */

/** The room beside the bar for the numbers of its marks. */
private val MeterNumbers = 22.dp

/** The zone colour of [zone] in the current theme. */
@Composable
internal fun zoneColour(zone: MeterZone): Color {
    val tokens = AtriumTokens.current
    return when (zone) {
        MeterZone.Calm -> tokens.meterCalm
        MeterZone.Loud -> tokens.meterLoud
        MeterZone.TooLoud -> tokens.meterTooLoud
    }
}

/**
 * What a meter says in words for [sound] at [levelDb] dB SPL: how loud it reaches the listener and in
 * which zone, or that it is not heard (silenced, resting, paused: the engine reads the floor).
 */
internal fun reachSentence(sound: String, levelDb: Float): String =
    if (levelDb <= MeterScale.Floor) {
        "$sound is not heard now"
    } else {
        val zone = MeterScale.zoneOf(levelDb)
        "$sound reaches you at ${levelDb.roundToInt()} dB SPL" + if (zone == MeterZone.Calm) "" else ", ${zone.label}"
    }

/**
 * The meter called [name] ("Meter Frogs"), for the sound [sound]: lit to [levelDb] and holding a line at
 * [heldDb] (both dB SPL at the listener). Anything reading the window gets [reachSentence] as its state.
 */
@Composable
internal fun LevelMeter(levelDb: Float, heldDb: Float, sound: String, name: String, id: String, modifier: Modifier = Modifier) {
    val tokens = AtriumTokens.current
    val measurer = rememberTextMeasurer()
    val calm = tokens.meterCalm
    val loud = tokens.meterLoud
    val tooLoud = tokens.meterTooLoud
    val sentence = reachSentence(sound, levelDb)
    Canvas(
        modifier.width(AtriumSize.MixerMeterBar + MeterNumbers).fillMaxHeight()
            .node(id = id, name = name, kind = "meter")
            .semantics { stateDescription = sentence },
    ) {
        val barWidth = AtriumSize.MixerMeterBar.toPx()
        val top = 6.dp.toPx()
        val height = size.height - 2 * top
        fun yOf(position: Float) = top + height * (1f - position)
        val lit = MeterScale.position(levelDb)
        val zones = listOf(
            Triple(0f, MeterScale.position(AtriumMeter.CalmUpTo), calm),
            Triple(MeterScale.position(AtriumMeter.CalmUpTo), MeterScale.position(AtriumMeter.LoudUpTo), loud),
            Triple(MeterScale.position(AtriumMeter.LoudUpTo), 1f, tooLoud),
        )
        for ((from, to, colour) in zones) {
            val litTo = lit.coerceIn(from, to)
            // Unlit, a zone is its colour thinned out; lit, it is the colour itself.
            drawRect(colour.copy(alpha = UnlitAlpha), Offset(0f, yOf(to)), Size(barWidth, yOf(from) - yOf(to)))
            if (litTo > from) drawRect(colour, Offset(0f, yOf(litTo)), Size(barWidth, yOf(from) - yOf(litTo)))
        }
        val marks = visibleMarks(MeterScale.Marks, height)
        for ((db, y) in marks) {
            // A gap of paper across the bar at every mark but the top, as a hardware meter is ruled.
            if (db != MeterScale.Marks.first()) drawLine(tokens.surface, Offset(0f, top + y), Offset(barWidth, top + y), 1.dp.toPx())
            drawLine(tokens.textMuted, Offset(barWidth + 1.dp.toPx(), top + y), Offset(barWidth + 4.dp.toPx(), top + y), 1.dp.toPx())
            val label = measurer.measure(db.roundToInt().toString(), TextStyle(fontSize = AtriumType.Tick, color = tokens.textMuted))
            drawText(label, topLeft = Offset(barWidth + 6.dp.toPx(), top + y - label.size.height / 2f))
        }
        val held = MeterScale.position(heldDb)
        if (held > HeldVisibleFrom) drawLine(tokens.text, Offset(0f, yOf(held)), Offset(barWidth, yOf(held)), 2.dp.toPx())
    }
}

/** How much of its colour a zone shows where the level has not reached it. */
private const val UnlitAlpha = .2f

/** A held peak under this far up the bar is not drawn: it would sit on the floor. */
private const val HeldVisibleFrom = .01f
