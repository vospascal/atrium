package atrium.app.editor

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitTouchSlopOrCancellation
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.isCtrlPressed
import androidx.compose.ui.input.pointer.isMetaPressed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import atrium.app.session.LocalGestures
import atrium.app.ui.AtriumShape
import atrium.app.ui.AtriumSize
import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType
import atrium.app.ui.Hint
import atrium.app.ui.hinted
import atrium.app.ui.keyboardSlider
import atrium.app.ui.node
import kotlin.math.roundToInt

/*
 * A sound's fader on a mixer strip: a vertical slot with a cap, where up is louder. The level is
 * the sound's own (dB SPL at 1 m, what the inspector's Level slider sets), from
 * [QuietestLayerLevel] to [LoudestLayerLevel], evenly spaced since a level in dB is already the
 * ear's scale. What it does is decided here, apart from the drawing, so it can be tested.
 */

/** How much an arrow key moves a fader (dB), as the inspector's Level slider: half a decibel, ten times that with Shift. */
internal const val FaderStep = .5f

/** How much a drag moves the fader while ⌘ or Ctrl is held, against the same drag without it. */
internal const val FaderFineFactor = .1f

/** The finest level a fader sets (dB): a drag never writes a longer number into the scene. */
private const val FaderResolution = .05f

/** How far up its travel a fader at [level] stands, 0 to 1. */
internal fun faderPosition(level: Float): Float =
    ((level - QuietestLayerLevel) / (LoudestLayerLevel - QuietestLayerLevel)).coerceIn(0f, 1f)

/**
 * The level after a drag of [movedDown] pixels along a travel of [travel] pixels: the whole range for
 * the whole travel, a tenth of that with [fine]. Up (negative [movedDown]) is louder; it stops at the ends.
 */
internal fun draggedLevel(level: Float, movedDown: Float, travel: Float, fine: Boolean): Float {
    if (travel <= 0f) return level
    val factor = if (fine) FaderFineFactor else 1f
    val moved = level - movedDown / travel * (LoudestLayerLevel - QuietestLayerLevel) * factor
    return ((moved / FaderResolution).roundToInt() * FaderResolution).coerceIn(QuietestLayerLevel, LoudestLayerLevel)
}

/**
 * One drag of a fader, from the press at [pressedAt] (pixels down the fader) on a level of [level]. Each
 * level it gives is measured from the press, not added up from the pointer's steps, so the cap stays
 * under the pointer: rounding each step to [FaderResolution] on its own made slow drags lag or run
 * ahead, and the distance moved before the drag began (the touch slop) was lost. When ⌘ or Ctrl is
 * pressed or let go during the drag, the drag starts again from where the fader is.
 */
internal class FaderDrag(level: Float, pressedAt: Float, private val travel: Float, fine: Boolean) {
    private var fromLevel = level
    private var fromY = pressedAt
    private var wasFine = fine
    private var last = level

    /** The level with the pointer at [y] (pixels down the fader), [fine] or not. */
    fun levelAt(y: Float, fine: Boolean): Float {
        if (fine != wasFine) {
            fromLevel = last
            fromY = y
            wasFine = fine
        }
        // Pushed past an end, the fader waits there until the pointer comes back to it.
        last = draggedLevel(fromLevel, y - fromY, travel, fine)
        return last
    }
}

/** The level after [steps] arrow presses (negative is down; Shift counts ten each). */
internal fun steppedLevel(level: Float, steps: Int): Float =
    (level + steps * FaderStep).coerceIn(QuietestLayerLevel, LoudestLayerLevel)

/** The numbers the fader is ruled with (dB SPL at 1 m). */
private val FaderMarks = listOf(100f, 80f, 60f, 40f, 20f)

/** How wide the fader's numbers are (dp). */
private val FaderNumbers = 20.dp

/**
 * The fader called [name] ("Level Frogs") for a level of [level] dB SPL, which it says in words as
 * [valueText]. A drag, from its first movement to its release, and an arrow key held down are each one
 * gesture ([onLevel] is called all through it), so what it sets is one step to undo. A press that does not
 * move sets nothing. ⌘ or Ctrl while dragging moves it a tenth as far. When it is not [enabled], [hint] says why.
 */
@Composable
internal fun Fader(
    level: Float,
    onLevel: (Float) -> Unit,
    name: String,
    id: String,
    valueText: String,
    enabled: Boolean,
    hint: String?,
    modifier: Modifier = Modifier,
) {
    val gestures = LocalGestures.current
    val change = rememberUpdatedState(onLevel)
    val now = rememberUpdatedState(level)
    val focus = remember { FocusRequester() }
    val tokens = AtriumTokens.current
    val measurer = rememberTextMeasurer()
    val capHeight = 12.dp
    val range = QuietestLayerLevel..LoudestLayerLevel
    Hint(hint) {
        Canvas(
            modifier.width(AtriumSize.MixerFader).fillMaxHeight()
                .node(id = id, name = name)
                .semantics {
                    progressBarRangeInfo = ProgressBarRangeInfo(level.coerceIn(range), range)
                    if (!enabled) disabled()
                    setProgress { wanted ->
                        if (!enabled) return@setProgress false
                        gestures.begin()
                        change.value(wanted.coerceIn(range))
                        gestures.end()
                        true
                    }
                }
                .hinted(hint ?: valueText)
                .keyboardSlider(focus) { steps -> if (enabled) change.value(steppedLevel(now.value, steps)) }
                .pointerInput(enabled) {
                    if (!enabled) return@pointerInput
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        focus.requestFocus()
                        val travel = size.height - capHeight.toPx()
                        // Only a press that moves is a gesture; a click leaves the level where it was.
                        val moved = awaitTouchSlopOrCancellation(down.id) { pointer, _ -> pointer.consume() } ?: return@awaitEachGesture
                        gestures.begin()
                        try {
                            val faderDrag = FaderDrag(now.value, down.position.y, travel, currentEvent.isFine())
                            change.value(faderDrag.levelAt(moved.position.y, currentEvent.isFine()))
                            drag(moved.id) { pointer ->
                                change.value(faderDrag.levelAt(pointer.position.y, currentEvent.isFine()))
                                pointer.consume()
                            }
                        } finally {
                            gestures.end()
                        }
                    }
                },
        ) {
            val ink = if (enabled) tokens.text else tokens.textDisabled
            val capTravel = size.height - capHeight.toPx()
            val slotX = size.width - (size.width - FaderNumbers.toPx()) / 2f
            val slotWidth = 4.dp.toPx()
            drawRoundRect(tokens.rail, Offset(slotX - slotWidth / 2f, capHeight.toPx() / 2f), Size(slotWidth, capTravel), CornerRadius(slotWidth / 2f))
            fun yOf(db: Float) = capHeight.toPx() / 2f + capTravel * (1f - faderPosition(db))
            for ((db, _) in visibleMarks(FaderMarks, capTravel, position = ::faderPosition)) {
                val y = yOf(db)
                drawLine(tokens.textMuted, Offset(slotX - 9.dp.toPx(), y), Offset(slotX - 5.dp.toPx(), y), 1.dp.toPx())
                val label = measurer.measure(db.roundToInt().toString(), TextStyle(fontSize = AtriumType.Tick, color = tokens.textMuted))
                drawText(label, topLeft = Offset(slotX - 9.dp.toPx() - 3.dp.toPx() - label.size.width, y - label.size.height / 2f))
            }
            val cap = Size(24.dp.toPx(), capHeight.toPx())
            val top = yOf(level) - cap.height / 2f
            drawRoundRect(ink, Offset(slotX - cap.width / 2f, top), cap, CornerRadius(AtriumShape.Mark.toPx()))
            drawLine(tokens.surface, Offset(slotX - cap.width / 2f + 3.dp.toPx(), top + cap.height / 2f), Offset(slotX + cap.width / 2f - 3.dp.toPx(), top + cap.height / 2f), 1.5.dp.toPx())
        }
    }
}

/** Whether ⌘ or Ctrl is held at this event: the drag is fine. */
private fun androidx.compose.ui.input.pointer.PointerEvent.isFine(): Boolean =
    keyboardModifiers.isCtrlPressed || keyboardModifiers.isMetaPressed
