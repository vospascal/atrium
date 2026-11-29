package atrium.app.editor

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import atrium.app.Point
import atrium.app.ink.LocalInkTint
import atrium.app.ink.parseColor
import atrium.app.session.Session
import atrium.app.ui.AtriumSize
import atrium.app.ui.AtriumSpace
import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType
import atrium.app.ui.Hint
import atrium.app.ui.PaperText
import atrium.app.ui.SmallChip
import atrium.app.ui.listRow
import atrium.app.ui.node
import atrium.engine.Command
import atrium.engine.EmitterKind
import atrium.engine.SourceDescription
import atrium.engine.SourceTelemetry
import kotlin.math.atan2

/*
 * The Mixer tab of the bottom panel: one strip for each sound of the scene, side by side in the
 * order the Layers panel lists them (scroll along when they do not fit). A strip is what SoundCraft's
 * mix window has for a track, without its inserts, sends and outputs: the sound's colour, name and
 * kind, a small map of where it lies around the listener, a meter of how loudly it reaches the
 * listener, a fader for its level, and Mute and Solo. Everything it changes it changes through the
 * session, as the Layers panel and the inspector do, so the same sound is in one state everywhere.
 */

/** What a sound is called in the mixer: [Point] in a place, [Ambient] with no place. SoundCraft's BED and OBJECT, in Atrium's words. */
internal fun kindLabel(sound: SourceDescription): String = if (sound.emitterKind == EmitterKind.FIELD) "Ambient" else "Point"

/** The sounds of [sounds] in the order the Layers panel lists them: its folders in turn, and in each its sounds. */
internal fun inLayersOrder(sounds: List<SourceDescription>): List<SourceDescription> =
    layerTree(sounds, { it.group }).sounds

/**
 * The mixer: a strip for each of the scene's sounds, [selection] marking the selected ones, a click on
 * a strip selecting its sound as one on the map or in the Layers panel does.
 */
@Composable
internal fun MixerPanel(session: Session, selection: Selection, onSelection: (Selection) -> Unit, modifier: Modifier = Modifier) {
    val sounds = inLayersOrder(session.description?.sources.orEmpty())
    if (sounds.isEmpty()) {
        Box(modifier.fillMaxWidth().padding(AtriumSpace.PanelEdge)) {
            PaperText("No sounds in this scene yet.", AtriumType.Label, AtriumTokens.current.textMuted)
        }
        return
    }
    val keys = remember { HeldKeys() }
    // A panel too short for a strip's parts scrolls up and down; one too narrow for every strip, along.
    BoxWithConstraints(modifier) {
        val stripHeight = maxOf(maxHeight, StripMinimumHeight)
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState())) {
            Row(Modifier.height(stripHeight).horizontalScroll(rememberScrollState()).then(keys.watch), horizontalArrangement = Arrangement.Start) {
                sounds.forEachIndexed { index, sound ->
                    Strip(session, sound, index, sound.id in selection) { onSelection(selection.clicked(sound.id, keys.adding)) }
                }
            }
        }
    }
}

/** What a strip needs at least to draw its parts one under the other, before its fader gets any travel. */
private val StripMinimumHeight = 200.dp + AtriumSize.MixerFaderTravel

/** One strip: the sound [sound] as the [index]th, [selected] when its sound is. [onSelect] is a click anywhere on it that no control takes. */
@Composable
private fun Strip(session: Session, sound: SourceDescription, index: Int, selected: Boolean, onSelect: () -> Unit) {
    val tokens = AtriumTokens.current
    val divider = tokens.divider
    val tint = LocalInkTint.current
    val colour = tint ?: parseColor(sound.color)
    val live: SourceTelemetry? = session.telemetry?.sources?.firstOrNull { it.sound == sound.id }
    val listener = session.description?.listener
    val at = live?.position ?: sound.position
    val east = if (listener == null) 0f else at.x - listener.x
    val north = if (listener == null) 0f else at.y - listener.y
    val facing = session.telemetry?.listenerFacing
    val heading = facing?.let { atan2(it.y, it.x) } ?: (kotlin.math.PI.toFloat() / 2f)
    val muteCommand = Command.SoundMute(sound.id, !sound.muted)
    val canMute = session.can(muteCommand)
    val soloing = sound.id in session.heardAlone
    Column(
        Modifier.width(AtriumSize.MixerStrip).fillMaxHeight()
            .listRow(index, selected)
            .drawBehind { drawLine(divider, Offset(size.width - .5f, 0f), Offset(size.width - .5f, size.height), 1f) }
            .node(id = "mixer.strip.${sound.id}", name = sound.name, kind = "strip", selected = selected, muted = sound.muted)
            .semantics { onClick(label = "Select ${sound.name}") { onSelect(); true } }
            .pointerInput(sound.id) { detectTapGestures { onSelect() } },
    ) {
        Box(Modifier.fillMaxWidth().height(StripBand).background(colour))
        Column(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp)) {
            Hint(sound.name) {
                PaperText(sound.name, AtriumType.Label, tokens.text, if (selected) FontWeight.Bold else FontWeight.SemiBold, singleLine = true)
            }
            PaperText(kindLabel(sound), AtriumType.Annotation, tokens.textMuted, singleLine = true)
        }
        Box(Modifier.fillMaxWidth().padding(vertical = 2.dp), contentAlignment = Alignment.Center) {
            MiniMap(
                east, north, heading,
                ambient = sound.emitterKind == EmitterKind.FIELD,
                arc = sound.arc,
                color = colour,
                silenced = sound.muted,
                description = "${sound.name} lies ${awayLabel(Point(east, north))} from you",
            )
        }
        Row(Modifier.fillMaxWidth().weight(1f).heightIn(AtriumSize.MixerFaderTravel).padding(horizontal = 6.dp, vertical = 4.dp), horizontalArrangement = Arrangement.SpaceBetween) {
            val levelCheck = session.can(Command.SoundLevel(sound.id, sound.spl))
            Fader(
                level = sound.spl,
                onLevel = { session.level(sound.id, it) },
                name = "Level ${sound.name}",
                id = "mixer.fader.${sound.id}",
                valueText = "${oneDecimal(sound.spl)} dB SPL ${if (sound.emitterKind == EmitterKind.FIELD) "everywhere" else "at 1 m"}",
                enabled = levelCheck.enabled,
                hint = levelCheck.reason,
            )
            LevelMeter(live?.levelDb ?: MeterScale.Floor, live?.peakHeldDb ?: MeterScale.Floor, sound.name, "Meter ${sound.name}", "mixer.meter.${sound.id}")
        }
        Column(Modifier.fillMaxWidth().padding(horizontal = 8.dp)) {
            PaperText(
                "${if (sound.emitterKind == EmitterKind.FIELD) "All round" else "At 1 m"} ${oneDecimal(sound.spl)}",
                AtriumType.Annotation, tokens.textMuted, singleLine = true,
            )
            PaperText("Heard ${(live?.levelDb ?: MeterScale.Floor).let { kotlin.math.round(it).toInt() }}", AtriumType.Annotation, tokens.textMuted, singleLine = true)
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            val button = Modifier.weight(1f).height(AtriumSize.MinimumTarget)
            SmallChip(
                "Mute", selected = sound.muted, enabled = canMute.enabled, name = "Mute ${sound.name}", hint = canMute.reason,
                id = "mixer.mute.${sound.id}", modifier = button,
            ) { session.toggleMute(listOf(sound)) }
            SmallChip(
                "Solo", selected = soloing, enabled = canMute.enabled, name = "Solo ${sound.name}", hint = canMute.reason,
                id = "mixer.solo.${sound.id}", modifier = button,
            ) { session.toggleSolo(sound.id) }
        }
        Spacer(Modifier.height(2.dp))
    }
}

/** The height of the band of the sound's colour across the top of a strip. */
private val StripBand = 5.dp
