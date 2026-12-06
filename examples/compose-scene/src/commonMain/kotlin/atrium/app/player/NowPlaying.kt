package atrium.app.player

import atrium.app.editor.ToolButton
import atrium.engine.HeadTrackingStatus
import atrium.app.ui.AtriumSpace

import atrium.app.ui.AtriumShape

import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import atrium.engine.SceneFile
import atrium.app.ink.InkField
import atrium.app.ink.InkStyle
import atrium.app.ui.PaperLevel
import atrium.app.ui.PaperText
import kotlin.math.roundToInt
import atrium.app.session.Session
import atrium.app.ui.Wordmark
import atrium.app.ink.inksFor

internal enum class PlayerView(val label: String, val inkStyle: InkStyle? = null) {
    Zen2("Zen 2", InkStyle.Layered),
    Zen3("Zen 3", InkStyle.Smoke),
    Map("3D Map"),
}

/** The scene in full: its ink or its map, its name and sounds, and transport. */
@Composable
internal fun NowPlaying(
    scene: SceneFile,
    session: Session,
    view: PlayerView,
    onViewChange: (PlayerView) -> Unit,
    onToggle: () -> Unit,
    onStep: (Int) -> Unit,
    navigation: @Composable () -> Unit,
) {
    val active = session.isActive(scene)
    val description = if (active) session.description else null
    val telemetry = if (active) session.telemetry else null
    // Pausing cuts off the sources while the pigment already in the water can fade.
    val playing = active && session.engine != null
    val inks = inksFor(scene, description, telemetry)
    val plumes = inks.flatMap { it.plumes }

    Box(Modifier.fillMaxSize()) {
        val style = view.inkStyle
        if (style != null) {
            InkField(
                if (playing) plumes else plumes.map { it.copy(strength = 0f) },
                AtriumTokens.current.listenerRing,
                flowKey = scene.path,
                modifier = Modifier.matchParentSize(),
                style = style,
            )
        }
        Column(Modifier.fillMaxSize()) {
            Box(Modifier.weight(1f).fillMaxWidth()) {
                if (view == PlayerView.Map) {
                    SceneMap(
                        telemetry, inks,
                        Modifier.fillMaxSize().padding(top = 120.dp, bottom = 260.dp),
                    )
                }
                Column(Modifier.fillMaxSize().padding(horizontal = AtriumSpace.ScreenGutter)) {
                    Row(Modifier.fillMaxWidth().padding(top = AtriumSpace.ScreenTop), verticalAlignment = Alignment.CenterVertically) {
                        Wordmark()
                        Spacer(Modifier.weight(1f))
                        if (active) PaperText("NOW PLAYING", AtriumType.Caption, AtriumTokens.current.textMuted, FontWeight.SemiBold, spacing = 2f)
                    }
                    Spacer(Modifier.height(28.dp))
                    ViewToggle(view, onViewChange, Modifier.align(Alignment.CenterHorizontally))
                    Spacer(Modifier.weight(1f))
                    PaperText(scene.title, AtriumType.Display, weight = FontWeight.Bold)
                    Spacer(Modifier.height(4.dp))
                    PaperText(scene.soundLine(), AtriumType.Subtitle)
                    val failure = session.failure
                    if (active && failure != null) {
                        Spacer(Modifier.height(8.dp))
                        PaperText("Did not start: $failure", AtriumType.Caption, AtriumTokens.current.textError)
                    }
                    Spacer(Modifier.height(32.dp))
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
                        PaperText("Prev", AtriumType.Heading, weight = FontWeight.SemiBold, modifier = Modifier.clickable(role = Role.Button) { onStep(-1) }.padding(12.dp))
                        Spacer(Modifier.width(40.dp))
                        RoundButton(size = 96, onClick = onToggle) {
                            PaperText(if (active) "Pause" else "Play", AtriumType.Wordmark, AtriumTokens.current.onControlFill, FontWeight.SemiBold)
                        }
                        Spacer(Modifier.width(40.dp))
                        PaperText("Next", AtriumType.Heading, weight = FontWeight.SemiBold, modifier = Modifier.clickable(role = Role.Button) { onStep(1) }.padding(12.dp))
                    }
                    // The listening volume, at hand under the transport while a scene plays: the same
                    // one Settings has, so moving either moves both.
                    if (playing) {
                        Spacer(Modifier.height(20.dp))
                        val volume = rememberListeningVolume(session)
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
                            PaperText("Volume", AtriumType.Caption, AtriumTokens.current.textMuted, FontWeight.SemiBold)
                            Spacer(Modifier.width(14.dp))
                            PaperLevel(volume.level, onChange = volume::set, name = "Volume", modifier = Modifier.width(260.dp))
                            Spacer(Modifier.width(14.dp))
                            PaperText("${(volume.level * 100).roundToInt()} %", AtriumType.Caption, AtriumTokens.current.textMuted, modifier = Modifier.width(44.dp))
                        }
                        // While a head is tracked: make the way it faces now straight ahead.
                        if (telemetry?.headTracking == HeadTrackingStatus.RECEIVING) {
                            Spacer(Modifier.height(12.dp))
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
                                ToolButton("Centre head", id = "player.centre-head", hint = CentreHeadHint, onClick = session::centreHead)
                            }
                        }
                    }
                    Spacer(Modifier.height(28.dp))
                }
            }
            navigation()
        }
    }
}

/** Switch visualization without changing playback. */
@Composable
private fun ViewToggle(view: PlayerView, onChange: (PlayerView) -> Unit, modifier: Modifier) {
    val colors = AtriumTokens.current
    val shape = RoundedCornerShape(AtriumShape.Pill)
    BoxWithConstraints(modifier.width(480.dp)) {
        val labelSize = if (maxWidth < 350.dp) AtriumType.Caption else AtriumType.Subtitle
        Row(Modifier.fillMaxWidth().clip(shape).background(colors.segment).border(1.5.dp, colors.segmentOutline, shape)) {
            PlayerView.entries.forEach { entry ->
                val chosen = entry == view
                Box(
                    Modifier.weight(1f)
                        .clip(shape)
                        .background(if (chosen) colors.segmentChosen else colors.segment)
                        .selectable(selected = chosen, role = Role.Tab) { onChange(entry) }
                        .padding(vertical = 12.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    PaperText(entry.label, labelSize, if (chosen) colors.onSegmentChosen else colors.onSegment, FontWeight.SemiBold)
                }
            }
        }
    }
}

/** What Centre head does, as its hint says it. */
internal const val CentreHeadHint = "Look the way you want to face, then press: that becomes straight ahead"
