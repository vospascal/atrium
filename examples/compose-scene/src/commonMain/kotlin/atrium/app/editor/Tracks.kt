package atrium.app.editor

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

import atrium.app.ui.AtriumSpace
import atrium.app.ui.AtriumSize

import atrium.app.ui.AtriumShape

import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType

import androidx.compose.foundation.Canvas
import androidx.compose.ui.draw.drawBehind
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import atrium.app.ink.LocalInkTint
import atrium.app.ui.PaperText
import atrium.app.session.PlannedAhead
import atrium.app.ui.ScrollArea
import atrium.app.session.Session
import atrium.app.session.TrackMemory
import atrium.app.session.VoiceCount
import atrium.app.ui.labelsThatFit
import atrium.app.ui.listRow
import atrium.app.ink.parseColor
import atrium.app.ui.resizePointer

/** How much of the past the tracks can show, as a picture editor's zoom: (seconds, label). */
private val TrackZooms = listOf(30.0 to "30 s", 120.0 to "2 min", TrackMemory to "10 min")

/** The share of the strip given to what is still to come: a quarter, right of now. */
private const val AheadShare = .25

/** How many moments a condition lane is drawn from. */
private const val LaneSteps = 160

/** What the bottom panel shows under its timeline. */
internal enum class BottomTab { Tracks, Analysis, Lab, Mixer }

/** Seconds into the playing scene, read every frame, as the ruler's "now". */
@Composable
private fun playhead(session: Session): Double {
    val now by produceState(session.sceneTime()) {
        while (true) withFrameMillis { value = session.sceneTime() }
    }
    return now
}

/**
 * The panel under the map, as a video editor's: on top the timeline, the meters and the zoom,
 * and the ruler; under them four tabs. Tracks shows the voices and the place's conditions and
 * Analysis what was heard, measured as it played, both on the ruler's time axis; the Lab tunes a
 * generator against a recording, on its own playhead; the Mixer has a strip for each sound, with no
 * time axis and so no ruler. The tab chosen is kept in [workspace]. [now] is the scene's time at the ruler's "now" line.
 */
@Composable
internal fun BottomPanel(
    session: Session,
    workspace: Workspace,
    selection: Selection,
    onSelection: (Selection) -> Unit,
    modifier: Modifier = Modifier,
    now: Double = playhead(session),
) {
    var shown by remember { mutableStateOf(TrackZooms[1].first) }
    val ahead = (shown * AheadShare).coerceAtMost(PlannedAhead.toDouble())
    val span = shown + ahead
    Column(modifier) {
        Overview(session, now, Modifier.fillMaxWidth().padding(start = AtriumSpace.PanelEdge, end = AtriumSpace.PanelEdge, top = 6.dp, bottom = 4.dp)) {
            Spacer(Modifier.width(14.dp))
            ChannelMeters(session)
            Spacer(Modifier.width(4.dp))
            TrackZooms.forEach { (seconds, label) ->
                PaperText(
                    label,
                    AtriumType.Label,
                    if (seconds == shown) AtriumTokens.current.text else AtriumTokens.current.textMuted,
                    if (seconds == shown) FontWeight.Bold else FontWeight.Normal,
                    modifier = Modifier.clickable(role = Role.Tab) { shown = seconds }.padding(horizontal = 6.dp, vertical = 2.dp),
                )
            }
        }
        // The mixer is not on the time axis, so it has no ruler to scrub.
        if (workspace.bottomTab != BottomTab.Mixer) {
            Row(Modifier.fillMaxWidth().padding(end = AtriumSpace.PanelEdge, bottom = 2.dp)) {
                Spacer(Modifier.width(HeaderWidth))
                // Dragging the ruler scrubs: the scene moves as far as the drag goes along it.
                Ruler(
                    shown, ahead,
                    Modifier.weight(1f).height(16.dp)
                        .pointerHoverIcon(resizePointer(acrossWidth = true))
                        .pointerInput(span) {
                            detectHorizontalDragGestures { change, amount ->
                                change.consume()
                                session.seek(session.sceneTime() + amount / size.width * span)
                            }
                        },
                )
            }
        }
        BottomTabs(workspace.bottomTab) { workspace.bottomTab = it }
        when (workspace.bottomTab) {
            BottomTab.Tracks -> TrackLanes(session, now, shown, ahead, selection, onSelection, Modifier.weight(1f))
            BottomTab.Analysis -> AnalysisLanes(session.analysis, now, shown, ahead, Modifier.weight(1f))
            BottomTab.Lab -> LabPanel(session.lab, Modifier.weight(1f))
            BottomTab.Mixer -> MixerPanel(session, selection, onSelection, Modifier.weight(1f))
        }
    }
}

/** The bottom panel's tabs, in the look of the side panel's: the chosen one bold, a hairline under them. */
@Composable
private fun BottomTabs(selected: BottomTab, onSelect: (BottomTab) -> Unit) {
    val line = AtriumTokens.current.divider
    Row(
        Modifier.fillMaxWidth().padding(start = 8.dp, end = AtriumSpace.PanelEdge, top = 2.dp)
            .drawBehind { drawLine(line, Offset(0f, size.height - .5f), Offset(size.width, size.height - .5f), 1f) },
    ) {
        BottomTab.entries.forEach { tab ->
            PaperText(
                tab.name,
                AtriumType.Caption,
                if (tab == selected) AtriumTokens.current.text else AtriumTokens.current.textMuted,
                if (tab == selected) FontWeight.Bold else FontWeight.Normal,
                singleLine = true,
                modifier = Modifier.clickable(role = Role.Tab) { onSelect(tab) }.padding(horizontal = 6.dp, vertical = 4.dp),
            )
        }
    }
}

/**
 * Every voice of the engine as a track, the way a multitrack editor shows
 * them: a header with the voice's number and the sound in it, the past as
 * clips, each named after its take and outlined by its level, and right of
 * the "now" line the takes the plan has already decided, drawn open. A sound
 * with layers has a sub-lane under its track for each, with its name and its
 * own level, folded away with the triangle in its header. Above the voices,
 * the place's conditions as lanes, past and future alike, where the scene's
 * kind shows them. An empty voice is a free track a sound can be added to.
 */
@Composable
private fun TrackLanes(
    session: Session,
    now: Double,
    shown: Double,
    ahead: Double,
    selection: Selection,
    onSelection: (Selection) -> Unit,
    modifier: Modifier = Modifier,
) {
    val sounds = session.description?.sources.orEmpty()
    val keys = remember { HeldKeys() }
    val history = session.tracks
    val text = rememberTextMeasurer()
    val ink = AtriumTokens.current.text
    val faint = AtriumTokens.current.rail
    val playhead = AtriumTokens.current.playhead
    val muted = AtriumTokens.current.textMuted
    val tint = LocalInkTint.current
    val span = shown + ahead
    val lanes by produceState(emptyList<atrium.engine.Conditions>(), shown, session.engine) {
        while (true) {
            value = session.conditionsAround(-shown.toFloat(), ahead.toFloat(), LaneSteps)
            kotlinx.coroutines.delay(500)
        }
    }
    // Where a moment on the session's clock lies across the strip, 0 to 1.
    fun along(seconds: Double) = ((seconds - (now - shown)) / span).toFloat()
    val nowAt = (shown / span).toFloat()
    // The sounds whose layers are folded away; every sound's layers show until folded.
    var folded by remember { mutableStateOf(emptySet<String>()) }
    val conditionLanes = if (session.shows(ScenePart.ConditionLanes)) Condition.entries else emptyList()
    // The lanes and the voices scroll together under the fixed ruler when the panel is short.
    ScrollArea(modifier) {
        for (condition in conditionLanes) {
            Row(Modifier.fillMaxWidth().height(AtriumSize.LaneRow), verticalAlignment = Alignment.CenterVertically) {
                Row(Modifier.width(HeaderWidth).padding(start = 36.dp), verticalAlignment = Alignment.CenterVertically) {
                    PaperText(condition.label, AtriumType.Annotation, AtriumTokens.current.textMuted)
                }
                Canvas(Modifier.weight(1f).fillMaxHeight().padding(end = AtriumSpace.PanelEdge)) {
                    drawLine(faint, Offset(0f, size.height), Offset(size.width, size.height), 1f)
                    if (lanes.size < 2) return@Canvas
                    val area = Path().apply {
                        moveTo(0f, size.height)
                        lanes.forEachIndexed { index, conditions ->
                            val x = size.width * index / (lanes.size - 1)
                            lineTo(x, size.height - (size.height - 2.dp.toPx()) * condition.of(conditions))
                        }
                        lineTo(size.width, size.height)
                        close()
                    }
                    drawPath(area, ink.copy(alpha = .14f))
                    drawLine(playhead, Offset(size.width * nowAt, 0f), Offset(size.width * nowAt, size.height), 1.dp.toPx())
                }
            }
        }
        for (slot in 0 until VoiceCount) {
            val sound = sounds.firstOrNull { it.slot.toInt() == slot }
            val audition = slot == AuditionTrack && sound == null
            val chosen = sound != null && sound.id in selection
            Row(
                keys.watch.fillMaxWidth().height(AtriumSize.TrackRow)
                    .listRow(slot, chosen)
                    .clickable(enabled = sound != null, role = Role.Button) { sound?.let { onSelection(selection.clickedInList(it.id, keys.adding)) } },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(Modifier.width(HeaderWidth).padding(start = AtriumSpace.PanelEdge), verticalAlignment = Alignment.CenterVertically) {
                    PaperText("${slot + 1}", AtriumType.Annotation, AtriumTokens.current.textMuted, modifier = Modifier.width(22.dp))
                    val dot = if (sound == null) AtriumTokens.current.rail else tint ?: parseColor(sound.color)
                    Canvas(Modifier.width(14.dp).height(8.dp)) { drawCircle(dot, size.height / 2, Offset(size.height / 2, size.height / 2)) }
                    PaperText(
                        sound?.name ?: if (audition) "Preview" else "Empty",
                        AtriumType.Label,
                        if (sound != null) AtriumTokens.current.text else AtriumTokens.current.textMuted,
                        if (chosen) FontWeight.Bold else FontWeight.Normal,
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    if (sound != null && sound.layers.isNotEmpty()) {
                        val open = sound.id !in folded
                        PaperText(
                            if (open) "▾" else "▸",
                            AtriumType.Annotation,
                            AtriumTokens.current.textMuted,
                            modifier = Modifier.clickable(role = Role.Button) {
                                folded = if (open) folded + sound.id else folded - sound.id
                            }.padding(horizontal = 6.dp),
                        )
                    }
                }
                Canvas(Modifier.weight(1f).fillMaxHeight().padding(end = AtriumSpace.PanelEdge)) {
                    history.version
                    val top = 2.dp.toPx()
                    val height = size.height - 2 * top
                    drawLine(faint, Offset(0f, size.height), Offset(size.width, size.height), 1f)
                    val color = when {
                        sound == null -> muted
                        chosen -> tint ?: parseColor(sound.color)
                        else -> ink
                    }
                    clipRect {
                        for (clip in history.clipsOf(slot)) {
                            val left = size.width * along(clip.start)
                            val right = (size.width * along(clip.end)).coerceAtLeast(left + 2f)
                            val alpha = if (clip.muted) .18f else if (chosen) .9f else .55f
                            drawRoundRect(color.copy(alpha = alpha * .35f), Offset(left, top), Size(right - left, height), CornerRadius(AtriumShape.Clip.toPx()))
                            drawOutline(clip.levels, left, right, top, height, color.copy(alpha = alpha))
                            drawTakeName(sound?.takes?.getOrNull(clip.take)?.name, left, right, top, text, ink)
                        }
                        // What the plan has decided, still to come: open clips right of now.
                        for (planned in session.planned) {
                            if (planned.sound != sound?.id) continue
                            val left = size.width * along(now + planned.startsIn)
                            val right = (size.width * along(now + planned.startsIn + planned.seconds)).coerceAtLeast(left + 2f)
                            drawRoundRect(
                                color.copy(alpha = if (chosen) .8f else .45f),
                                Offset(left, top), Size(right - left, height), CornerRadius(AtriumShape.Clip.toPx()),
                                style = androidx.compose.ui.graphics.drawscope.Stroke(1.dp.toPx()),
                            )
                            drawTakeName(sound.takes.getOrNull(planned.take.toInt())?.name, left, right, top, text, muted)
                        }
                    }
                    drawLine(playhead, Offset(size.width * nowAt, 0f), Offset(size.width * nowAt, size.height), 1.dp.toPx())
                }
            }
            val layers = if (sound == null || sound.id in folded) emptyList() else sound.layers
            val layerColor = if (chosen) tint ?: parseColor(sound.color) else ink
            layers.forEachIndexed { index, layer ->
                val branch = if (index == layers.lastIndex) "└" else "├"
                Row(Modifier.fillMaxWidth().height(AtriumSize.LayerRow), verticalAlignment = Alignment.CenterVertically) {
                    Row(Modifier.width(HeaderWidth).padding(start = 36.dp), verticalAlignment = Alignment.CenterVertically) {
                        PaperText("$branch ${layer.name}", AtriumType.Annotation, if (layer.mute && !layer.solo) AtriumTokens.current.textMuted else AtriumTokens.current.text, singleLine = true)
                    }
                    Canvas(Modifier.weight(1f).fillMaxHeight().padding(end = AtriumSpace.PanelEdge)) {
                        history.version
                        val top = 1.dp.toPx()
                        val height = size.height - 2 * top
                        clipRect {
                            for (clip in history.clipsOf(slot)) {
                                val left = size.width * along(clip.start)
                                val right = (size.width * along(clip.end)).coerceAtLeast(left + 2f)
                                val levels = clip.layers.map { it.getOrElse(index) { 0f } }
                                drawOutline(levels, left, right, top, height, layerColor.copy(alpha = if (clip.muted) .18f else .45f))
                            }
                        }
                        drawLine(playhead, Offset(size.width * nowAt, 0f), Offset(size.width * nowAt, size.height), 1.dp.toPx())
                    }
                }
            }
        }
    }
}

/** A take's name inside its clip, when the clip is wide enough to hold it. */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawTakeName(
    name: String?,
    left: Float,
    right: Float,
    top: Float,
    text: androidx.compose.ui.text.TextMeasurer,
    color: androidx.compose.ui.graphics.Color,
) {
    if (name == null || right - left <= 60.dp.toPx()) return
    val label = text.measure(name, TextStyle(fontSize = AtriumType.Legend, color = color))
    if (label.size.width < right - left - 8.dp.toPx()) {
        drawText(label, topLeft = Offset(left + 4.dp.toPx(), top + 1.dp.toPx()))
    }
}

/** A level outline inside a clip, from [levels] across it, rising from its foot like a waveform's upper half. */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawOutline(
    levels: List<Float>,
    left: Float,
    right: Float,
    top: Float,
    height: Float,
    color: androidx.compose.ui.graphics.Color,
) {
    if (levels.size < 2) return
    val foot = top + height
    val outline = Path().apply {
        moveTo(left, foot)
        levels.forEachIndexed { index, level ->
            val x = left + (right - left) * index / (levels.size - 1)
            lineTo(x, foot - height * .85f * level)
        }
        lineTo(right, foot)
        close()
    }
    drawPath(outline, color)
}

/** Time along the top of the tracks: back from now on the left, ahead of it on the right. */
@Composable
private fun Ruler(shown: Double, ahead: Double, modifier: Modifier) {
    val text = rememberTextMeasurer()
    val muted = AtriumTokens.current.textMuted
    val span = shown + ahead
    val step = (shown / 4).toInt()
    Canvas(modifier) {
        // Now first, then outward from it: in a narrow panel the ones farthest back give way.
        val marks = listOf(0) + (if (ahead >= step) listOf(step) else emptyList()) + (1..4).map { -it * step }
        val labels = marks.map { secondsFromNow ->
            val x = size.width * ((secondsFromNow + shown) / span).toFloat()
            val magnitude = kotlin.math.abs(secondsFromNow)
            val clock = "${magnitude / 60}:${(magnitude % 60).toString().padStart(2, '0')}"
            val label = when {
                secondsFromNow == 0 -> "now"
                secondsFromNow < 0 -> "−$clock"
                else -> "+$clock"
            }
            val measured = text.measure(label, TextStyle(fontSize = AtriumType.Legend, color = muted))
            measured to (x - measured.size.width / 2f).coerceIn(0f, size.width - measured.size.width)
        }
        val kept = labelsThatFit(labels.map { (measured, at) -> at..(at + measured.size.width) }, 6.dp.toPx())
        labels.forEachIndexed { index, (measured, at) ->
            if (index in kept) drawText(measured, topLeft = Offset(at, 0f))
        }
    }
}

/** The width of the lanes' names, left of the strip that lines up with the ruler. */
internal val HeaderWidth = 150.dp

/** The voice a preset or a take is heard from on its own; shown as Preview when no sound holds it. */
private const val AuditionTrack = VoiceCount - 1
