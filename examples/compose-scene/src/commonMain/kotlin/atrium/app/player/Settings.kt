package atrium.app.player


import atrium.app.ui.AtriumSpace

import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import atrium.app.AgentControl
import atrium.engine.ChannelMode
import atrium.engine.HeadTracker
import atrium.engine.HeadTrackingStatus
import atrium.engine.RenderMode
import atrium.engine.headTrackers
import kotlin.math.roundToInt
import atrium.app.ui.Appearance
import atrium.app.ui.Chip
import atrium.app.ui.Look
import atrium.app.ui.PaperLevel
import atrium.app.ui.PaperText
import atrium.app.session.Session
import atrium.app.ui.Wordmark
import atrium.app.bearingLabel

/**
 * How the player looks and how the scene reaches you: appearance, ink, output, head tracking, volume, editor.
 * Where the platform offers [control], the switch for it comes before the scene's own settings: it must
 * be there with nothing playing.
 */
@Composable
internal fun Settings(session: Session, look: Look, control: AgentControl?, onEdit: () -> Unit) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp)) {
        Box(Modifier.padding(top = AtriumSpace.ScreenTop)) { Wordmark() }
        PaperText("Settings", AtriumType.Hero, weight = FontWeight.Bold, modifier = Modifier.padding(top = 24.dp, bottom = 8.dp))

        Section("Appearance")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Appearance.entries.forEach { entry ->
                Chip(entry.name, selected = entry == look.appearance) { look.appearance = entry }
            }
        }

        Section("Ink")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Chip("Color", selected = !look.monochrome) { look.monochrome = false }
            Chip("Monochrome", selected = look.monochrome) { look.monochrome = true }
        }

        Section("Edit")
        Chip("Open the editor", selected = false, onClick = onEdit)

        if (control != null) {
            Section("Control")
            Chip("Agent control", selected = control.port != null) { control.turn(control.port == null) }
            Spacer(Modifier.height(10.dp))
            PaperText(
                control.failure ?: control.port?.let { "Listening on 127.0.0.1:$it. A program on this computer can see and drive the app." }
                    ?: "Lets a program on this computer inspect, click and screenshot the app, and edit what plays. Off until switched on.",
                AtriumType.Caption,
                AtriumTokens.current.textMuted,
            )
        }

        Section("Receivers")
        ReceiverList(
            session.receivers,
            session.engine?.let {
                ReceiverSending(session.playingOn, session.switchingTo, session.receiverFailure, session::playOn)
            },
        )

        if (session.engine == null) {
            Spacer(Modifier.height(28.dp))
            PaperText("Play a scene to choose its output and volume.", AtriumType.Action, AtriumTokens.current.textMuted)
            return@Column
        }

        Section("Output")
        val current = session.telemetry?.output
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            session.outputs.forEach { output ->
                Chip("${output.renderMode.label} · ${output.channelMode.label}", selected = output == current) {
                    session.chooseOutput(output)
                }
            }
        }

        Section("Calibration")
        val calibration = session.calibration
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Chip("Off", selected = calibration == null) { session.chooseCalibration(null) }
            CalibrationPreset.entries.forEach { preset ->
                Chip(preset.label, selected = calibration == preset.fullScaleDbSpl) {
                    session.chooseCalibration(preset.fullScaleDbSpl)
                }
            }
        }
        if (calibration != null) {
            Spacer(Modifier.height(10.dp))
            PaperText("Full scale is ${calibration.roundToInt()} dB SPL", AtriumType.BodyLarge, AtriumTokens.current.textMuted)
            val span = CalibrationRange.endInclusive - CalibrationRange.start
            PaperLevel(
                (calibration - CalibrationRange.start) / span,
                onChange = { along -> session.chooseCalibration((CalibrationRange.start + along * span).roundToInt().toFloat()) },
                name = "Full scale",
                modifier = Modifier.fillMaxWidth(),
                step = 1f / span,
                range = CalibrationRange,
            )
        }
        Spacer(Modifier.height(10.dp))
        PaperText(
            if (calibration == null) {
                "Off, the scene plays at its own level, which a laptop at full volume plays far too quietly. " +
                    "Say how loud this output is, with the computer's volume at its top, and each sound is heard at its real level."
            } else {
                "Set the computer's volume to its top. Each sound is raised to its real level from this output; " +
                    "what is louder than it can play is held under full scale."
            },
            AtriumType.Caption,
            AtriumTokens.current.textMuted,
        )

        val trackers = remember { headTrackers() }
        if (trackers.isNotEmpty()) {
            Section("Head tracking")
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Chip("Off", selected = session.headTracker == null) { session.chooseHeadTracker(null) }
                trackers.forEach { tracker ->
                    Chip(tracker.label, selected = tracker == session.headTracker) {
                        session.chooseHeadTracker(tracker)
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
            PaperText(
                session.headTrackingFailure ?: when (session.telemetry?.headTracking) {
                    HeadTrackingStatus.RECEIVING ->
                        "Receiving head movement · facing " +
                            "${session.telemetry?.listenerFacing?.let(::bearingLabel)}. The 3D map shows it."
                    HeadTrackingStatus.WAITING ->
                        "Switched on, but no head movement is arriving. " + when (session.headTracker) {
                            HeadTracker.SONY ->
                                "In the Sony app, set Bluetooth Connection Quality to Prioritize Stable " +
                                    "Connection. Then forget the headphones on this Mac and pair them again."
                            HeadTracker.AIR_PODS ->
                                "Put the AirPods in your ears and check they are connected to this Mac. " +
                                    "The first time, allow AirPodsBridge to use motion when macOS asks."
                            else -> "Start your tracker and point it at port 4242 on this machine."
                        }
                    else -> "For headphones. Turn your head and the place stays where it is."
                },
                AtriumType.Caption,
                AtriumTokens.current.textMuted,
            )
        }

        Section("Volume")
        val volume = rememberListeningVolume(session)
        PaperText("${(volume.level * 100).roundToInt()} %", AtriumType.BodyLarge, AtriumTokens.current.textMuted)
        PaperLevel(volume.level, onChange = volume::set, name = "Volume", modifier = Modifier.fillMaxWidth())

        Spacer(Modifier.height(24.dp))
        val peak = session.telemetry?.peaksDb?.maxOrNull()
        PaperText("Peak ${peak?.let { "${it.roundToInt()} dBFS" } ?: "—"}", AtriumType.Caption, AtriumTokens.current.textMuted)
    }
}

/**
 * Outputs whose full scale is known well enough to start from: dB SPL where you sit, with the computer's
 * volume at its top. Measured with a meter it is better; the slider takes it from there.
 */
internal enum class CalibrationPreset(val label: String, val fullScaleDbSpl: Float) {
    LAPTOP("Laptop speakers", 80f),
    HEADPHONES("Headphones", 100f),
}

/** The full scales the slider offers (dB SPL), a quiet laptop to loud headphones. */
private val CalibrationRange = 60f..120f

@Composable
private fun Section(title: String) {
    Spacer(Modifier.height(28.dp))
    PaperText(title.uppercase(), AtriumType.Caption, AtriumTokens.current.textMuted, FontWeight.SemiBold, spacing = 2f)
    Spacer(Modifier.height(10.dp))
}

internal val RenderMode.label
    get() = when (this) {
        RenderMode.WORLD_LOCKED -> "World-locked"
        RenderMode.VBAP -> "VBAP"
        RenderMode.HRTF -> "Binaural"
        RenderMode.DBAP -> "DBAP"
        RenderMode.AMBISONICS -> "Ambisonics"
    }

private val HeadTracker.label
    get() = when (this) {
        HeadTracker.SONY -> "Sony headphones"
        HeadTracker.AIR_PODS -> "AirPods"
        HeadTracker.EXTERNAL -> "OpenTrack"
    }

internal val ChannelMode.label
    get() = when (this) {
        ChannelMode.STEREO -> "stereo"
        ChannelMode.QUAD -> "quad"
        ChannelMode.SURROUND51 -> "5.1"
    }
