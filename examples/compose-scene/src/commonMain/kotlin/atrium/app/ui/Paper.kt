package atrium.app.ui

import androidx.compose.runtime.getValue

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.TextStyle
import atrium.app.session.LocalGestures
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.sin
import atrium.app.ScratchSettings
import atrium.app.SettingsStore

/**
 * How the player looks. Restored from [store] when created and written back
 * on every change, so it outlives both a visit to the editor and a restart.
 */
@Stable
internal class Look(private val store: SettingsStore) {
    private val appearanceState = mutableStateOf(
        store.read(AppearanceKey)?.let { saved -> Appearance.entries.firstOrNull { it.name == saved } } ?: Appearance.Auto,
    )
    private val monochromeState = mutableStateOf(store.read(MonochromeKey) == "true")

    var appearance: Appearance
        get() = appearanceState.value
        set(value) {
            appearanceState.value = value
            store.write(AppearanceKey, value.name)
        }

    var monochrome: Boolean
        get() = monochromeState.value
        set(value) {
            monochromeState.value = value
            store.write(MonochromeKey, value.toString())
        }

    /** A look for a picture: [appearance] in place of the one chosen, the ink as chosen. It keeps nothing, so drawing with it changes no preference. */
    fun pictured(appearance: Appearance): Look =
        Look(ScratchSettings(mapOf(AppearanceKey to appearance.name, MonochromeKey to monochrome.toString())))

    private companion object {
        const val AppearanceKey = "appearance"
        const val MonochromeKey = "ink.monochrome"
    }
}

@Composable
internal fun PaperText(
    value: String,
    size: TextUnit,
    color: Color = AtriumTokens.current.text,
    weight: FontWeight = FontWeight.Normal,
    spacing: Float = 0f,
    modifier: Modifier = Modifier,
    align: TextAlign = TextAlign.Unspecified,
    /** Kept to one line, cut short with an ellipsis where it does not fit. */
    singleLine: Boolean = false,
) {
    BasicText(
        value,
        modifier,
        style = TextStyle(color = color, fontSize = size, fontWeight = weight, letterSpacing = spacing.sp, textAlign = align),
        maxLines = if (singleLine) 1 else Int.MAX_VALUE,
        softWrap = !singleLine,
        overflow = if (singleLine) androidx.compose.ui.text.style.TextOverflow.Ellipsis else androidx.compose.ui.text.style.TextOverflow.Clip,
    )
}

@Composable
internal fun Wordmark() = PaperText("ATRIUM", AtriumType.Wordmark, weight = FontWeight.Bold, spacing = 3.5f)

/**
 * A choice chip: filled when [selected]. Anything reading the window gets [label] as its name,
 * or [name] where the label alone would not tell it from another chip's, and the id [id] where a
 * script is to come back to it. A chip that is not [enabled] is drawn in the disabled colours and says
 * why in [hint] (see [Hint]).
 */
@Composable
internal fun Chip(label: String, selected: Boolean, name: String? = null, enabled: Boolean = true, hint: String? = null, id: String? = null, onClick: () -> Unit) {
    val tokens = AtriumTokens.current
    val shape = RoundedCornerShape(AtriumShape.Pill)
    Hint(hint) {
        Box(
            Modifier.border(1.dp, if (!enabled) tokens.textDisabled else if (selected) tokens.controlFill else tokens.controlOutline, shape)
                .background(if (selected && enabled) tokens.controlFill else tokens.surface, shape)
                .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
                .semantics { this.selected = selected }
                .node(id = id, name = name)
                .hinted(hint)
                .padding(horizontal = 14.dp, vertical = 8.dp),
        ) {
            PaperText(label, AtriumType.Body, if (!enabled) tokens.textDisabled else if (selected) tokens.onControlFill else tokens.text)
        }
    }
}

/**
 * A compact choice chip, for a bar of small actions: filled when [selected], faint when not [enabled],
 * and then [hint] says why (see [Hint]). [name] says which one it is where the label alone does not
 * (the S and M of each layer), and [id] is the one a script comes back to. [modifier] sizes it.
 */
@Composable
internal fun SmallChip(
    label: String,
    selected: Boolean = false,
    enabled: Boolean = true,
    name: String? = null,
    hint: String? = null,
    id: String? = null,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val tokens = AtriumTokens.current
    val shape = RoundedCornerShape(AtriumShape.Pill)
    Hint(hint) {
        Box(
            modifier.border(1.dp, if (!enabled) tokens.textDisabled else if (selected) tokens.controlFill else tokens.controlOutline, shape)
                .background(if (selected && enabled) tokens.controlFill else tokens.surface, shape)
                .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
                .semantics { this.selected = selected }
                .node(id = id, name = name)
                .hinted(hint)
                .padding(horizontal = 10.dp, vertical = 3.dp),
            contentAlignment = Alignment.Center,
        ) {
            PaperText(label, AtriumType.Label, when {
                !enabled -> tokens.textDisabled
                selected -> tokens.onControlFill
                else -> tokens.text
            }, singleLine = true)
        }
    }
}

/**
 * A thin 0–1 level on paper: tap or drag to set it. Once pressed it takes the
 * arrow keys, moving by [step] a press and ten times that with Shift. A drag, or an
 * arrow key held down, is one [Gestures] gesture, so what it edits is one undo step.
 * It is told to anything reading the window as a slider called [name] (it starts with the
 * label beside it), whose value is [value] across [range], the numbers the label shows,
 * and which can be set without dragging.
 */
@Composable
internal fun PaperLevel(
    value: Float,
    onChange: (Float) -> Unit,
    name: String,
    modifier: Modifier = Modifier,
    step: Float = .01f,
    range: ClosedFloatingPointRange<Float> = 0f..1f,
) {
    val change = rememberUpdatedState(onChange)
    val now = rememberUpdatedState(value)
    val gestures = LocalGestures.current
    val focus = remember { FocusRequester() }
    val track = AtriumTokens.current.rail
    val fill = AtriumTokens.current.controlFill
    Box(
        modifier.height(AtriumSize.SliderBand)
            .semantics {
                contentDescription = name
                progressBarRangeInfo = ProgressBarRangeInfo(range.start + value.coerceIn(0f, 1f) * (range.endInclusive - range.start), range)
                setProgress { wanted ->
                    gestures.begin()
                    change.value(((wanted - range.start) / (range.endInclusive - range.start)).coerceIn(0f, 1f))
                    gestures.end()
                    true
                }
            }
            .keyboardSlider(focus) { steps -> change.value((now.value + steps * step).coerceIn(0f, 1f)) }
            .pointerInput(Unit) {
                // A tap is a gesture of its own; so is each drag, from its start to its end.
                detectTapGestures {
                    focus.requestFocus()
                    gestures.begin()
                    change.value((it.x / size.width).coerceIn(0f, 1f))
                    gestures.end()
                }
            }
            .pointerInput(Unit) {
                detectDragGestures(
                    onDragStart = {
                        focus.requestFocus()
                        gestures.begin()
                    },
                    onDragEnd = { gestures.end() },
                    onDragCancel = { gestures.end() },
                ) { pointer, _ ->
                    change.value((pointer.position.x / size.width).coerceIn(0f, 1f))
                }
            },
    ) {
        Canvas(Modifier.fillMaxWidth().fillMaxHeight()) {
            val middle = size.height / 2
            val filled = size.width * value.coerceIn(0f, 1f)
            drawLine(track, Offset(0f, middle), Offset(size.width, middle), strokeWidth = 2.dp.toPx())
            drawLine(fill, Offset(0f, middle), Offset(filled, middle), strokeWidth = 2.dp.toPx())
            drawCircle(fill, 7.dp.toPx(), Offset(filled, middle))
        }
    }
}

@Composable
internal fun PlayIcon(color: Color, size: Dp, outline: Boolean = false) {
    Canvas(Modifier.size(size)) {
        val path = Path().apply {
            moveTo(this@Canvas.size.width * .24f, this@Canvas.size.height * .16f)
            lineTo(this@Canvas.size.width * .84f, this@Canvas.size.height * .5f)
            lineTo(this@Canvas.size.width * .24f, this@Canvas.size.height * .84f)
            close()
        }
        if (outline) drawPath(path, color, style = Stroke(width = 2.dp.toPx())) else drawPath(path, color)
    }
}

@Composable
internal fun StopIcon(color: Color, size: Dp) {
    Canvas(Modifier.size(size)) {
        drawRoundRect(color, cornerRadius = CornerRadius(this.size.width * .12f))
    }
}

@Composable
internal fun PauseIcon(color: Color, size: Dp) {
    Canvas(Modifier.size(size)) {
        val bar = Size(this.size.width * .2f, this.size.height * .64f)
        val top = this.size.height * .18f
        val radius = CornerRadius(bar.width / 3)
        drawRoundRect(color, Offset(this.size.width * .22f, top), bar, radius)
        drawRoundRect(color, Offset(this.size.width * .58f, top), bar, radius)
    }
}

/** Level bars that move while [playing]; still otherwise. */
@Composable
internal fun LevelBarsIcon(playing: Boolean, size: Dp) {
    val seconds by produceState(0f, playing) {
        if (!playing) return@produceState
        val start = withFrameMillis { it }
        while (true) withFrameMillis { value = (it - start) / 1000f }
    }
    val color = AtriumTokens.current.text
    Canvas(Modifier.size(size)) {
        val bars = 4
        val gap = this.size.width / (bars * 2f)
        repeat(bars) { bar ->
            val wave = if (playing) .5f + .5f * sin(seconds * (3.1f + bar * .9f) + bar * 1.7f) else .5f
            val height = this.size.height * (.3f + .65f * wave)
            val x = gap * (bar * 2 + .5f)
            drawLine(
                color,
                Offset(x, this.size.height),
                Offset(x, this.size.height - height),
                strokeWidth = gap * .9f,
            )
        }
    }
}
