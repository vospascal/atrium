package atrium.app.player

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.foundation.clickable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import atrium.app.bearingLabel
import atrium.app.session.Session
import atrium.app.ui.AtriumShape
import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType
import atrium.app.ui.Chip
import atrium.app.ui.PaperLevel
import atrium.app.ui.PaperText
import atrium.app.ui.node
import atrium.engine.HeadTracker
import atrium.engine.HeadTrackingStatus
import atrium.engine.OutputMode
import atrium.engine.Renderer
import atrium.engine.automaticRenderer
import atrium.engine.headTrackers
import atrium.engine.rendererRefusal
import kotlin.math.roundToInt

/**
 * The editor's **Sound**: the output mode as cards (it chooses the layout the plan below shows), the renderer as
 * chips with the ones that cannot draw this mode greyed and the reason written under them, head tracking for
 * headphones, and the calibration, folded away until asked for.
 */
@Composable
internal fun SoundSection(draft: SetupDraft, session: Session) {
    val setup = draft.setup
    val muted = AtriumTokens.current.textMuted

    Label("Output")
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        OutputMode.entries.forEach { mode ->
            ModeCard(mode, selected = mode == setup.outputMode) { draft.chooseMode(mode) }
        }
    }

    Spacer(Modifier.height(18.dp))
    Label("Renderer")
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Renderer.entries.forEach { renderer ->
            val refusal = rendererRefusal(setup.outputMode, renderer)
            Chip(
                renderer.label, selected = renderer == setup.renderer, enabled = refusal == null, hint = refusal,
                id = "setup.editor.renderer.${renderer.name.lowercase()}",
            ) { draft.chooseRenderer(renderer) }
        }
    }
    Spacer(Modifier.height(8.dp))
    val automatic = automaticRenderer(setup.outputMode)
    PaperText(
        if (automatic != null) "Automatic draws this as ${automatic.label}." else "The scene names its own renderer.",
        AtriumType.Caption, muted, modifier = Modifier.node(id = "setup.editor.renderer.automatic-note"),
    )
    rendererNotes(setup.outputMode).forEachIndexed { index, note ->
        PaperText(note, AtriumType.Caption, muted, modifier = Modifier.node(id = "setup.editor.renderer.note.$index"))
    }

    val trackers = remember { headTrackers() }
    if (setup.outputMode == OutputMode.HEADPHONES && trackers.isNotEmpty()) {
        Spacer(Modifier.height(18.dp))
        Label("Head tracking")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Chip("Off", selected = setup.headTracker == null, id = "setup.editor.tracker.off") { draft.chooseTracker(null) }
            trackers.forEach { tracker ->
                Chip(tracker.label, selected = tracker == setup.headTracker, id = "setup.editor.tracker.${tracker.name.lowercase()}") { draft.chooseTracker(tracker) }
            }
        }
        Spacer(Modifier.height(8.dp))
        PaperText(headTrackingNote(session, setup.headTracker), AtriumType.Caption, muted, modifier = Modifier.node(id = "setup.editor.tracker.note"))
    }

    Spacer(Modifier.height(18.dp))
    CalibrationPart(draft)
}

/**
 * What to say under the head tracking chips: how it works, and where the tracker the setup names is the one
 * running now, whether head movement is arriving and what to do when it is not.
 */
private fun headTrackingNote(session: Session, chosen: HeadTracker?): String {
    val running = chosen != null && chosen == session.headTracker && session.engine != null
    if (!running) return "Turn your head and the place stays where it is. Applied when the setup is in use."
    return session.headTrackingFailure ?: when (session.telemetry?.headTracking) {
        HeadTrackingStatus.RECEIVING ->
            "Receiving head movement · facing ${session.telemetry?.listenerFacing?.let(::bearingLabel)}. The 3D map shows it."
        HeadTrackingStatus.WAITING ->
            "Switched on, but no head movement is arriving. " + when (chosen) {
                HeadTracker.SONY ->
                    "In the Sony app, set Bluetooth Connection Quality to Prioritize Stable " +
                        "Connection. Then forget the headphones on this Mac and pair them again."
                HeadTracker.AIR_PODS ->
                    "Put the AirPods in your ears and check they are connected to this Mac. " +
                        "The first time, allow AirPodsBridge to use motion when macOS asks."
                else -> "Start your tracker and point it at port 4242 on this machine."
            }
        else -> "Turn your head and the place stays where it is."
    }
}

/** A small label over a group of controls in the editor. */
@Composable
internal fun Label(text: String) {
    PaperText(text, AtriumType.Label, AtriumTokens.current.textMuted, FontWeight.SemiBold)
    Spacer(Modifier.height(6.dp))
}

/** One output mode as a card: its name and a few words under it, filled when chosen. */
@Composable
private fun ModeCard(mode: OutputMode, selected: Boolean, onClick: () -> Unit) {
    val tokens = AtriumTokens.current
    val shape = RoundedCornerShape(AtriumShape.Control)
    Column(
        Modifier.width(112.dp)
            .border(1.dp, if (selected) tokens.controlFill else tokens.controlOutline, shape)
            .background(if (selected) tokens.controlFill else tokens.surface, shape)
            .selectable(selected = selected, role = Role.RadioButton, onClick = onClick)
            .node(id = "setup.editor.mode.${mode.name.lowercase()}", name = "${mode.title}, ${mode.caption}", selected = selected)
            .padding(horizontal = 12.dp, vertical = 10.dp),
    ) {
        PaperText(mode.title, AtriumType.Body, if (selected) tokens.onControlFill else tokens.text, FontWeight.SemiBold, singleLine = true)
        PaperText(mode.caption, AtriumType.Label, if (selected) tokens.onControlFill else tokens.textMuted, singleLine = true)
    }
}

/**
 * How loud this output plays full scale (dB SPL, with the computer's volume at its top): folded away, with what
 * it is now written beside its name. A scene's levels are calibrated dB SPL, so without it a laptop plays a quiet
 * scene unheard. It is the setup's, so a setup made for headphones brings the headphones' along.
 */
@Composable
private fun CalibrationPart(draft: SetupDraft) {
    val tokens = AtriumTokens.current
    val muted = tokens.textMuted
    var open by remember { mutableStateOf(false) }
    val calibration = draft.setup.calibration
    val now = calibration?.let { "${it.roundToInt()} dB SPL" } ?: "Off"
    Row(
        Modifier.fillMaxWidth()
            .clickable(role = Role.Button) { open = !open }
            .node(id = "setup.editor.calibration", name = "Calibration: $now", selected = open)
            .padding(vertical = 4.dp),
    ) {
        PaperText(if (open) "▾" else "▸", AtriumType.Body, muted, modifier = Modifier.width(18.dp))
        PaperText("Calibration", AtriumType.Label, muted, FontWeight.SemiBold)
        Spacer(Modifier.width(10.dp))
        PaperText(now, AtriumType.Label, muted)
    }
    if (!open) return
    Spacer(Modifier.height(8.dp))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Chip("Off", selected = calibration == null, id = "setup.editor.calibration.off") { draft.chooseCalibration(null) }
        CalibrationPreset.entries.forEach { preset ->
            Chip(preset.label, selected = calibration == preset.fullScaleDbSpl, id = "setup.editor.calibration.${preset.name.lowercase()}") {
                draft.chooseCalibration(preset.fullScaleDbSpl)
            }
        }
    }
    if (calibration != null) {
        Spacer(Modifier.height(10.dp))
        PaperText("Full scale is ${calibration.roundToInt()} dB SPL", AtriumType.BodyLarge, muted)
        val span = CalibrationRange.endInclusive - CalibrationRange.start
        PaperLevel(
            (calibration - CalibrationRange.start) / span,
            onChange = { along -> draft.chooseCalibration((CalibrationRange.start + along * span).roundToInt().toFloat()) },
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
        muted,
    )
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
