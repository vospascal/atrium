package atrium.app.player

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
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import atrium.app.editor.ToolButton
import atrium.app.session.Session
import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType
import atrium.app.ui.PaperField
import atrium.app.ui.PaperText
import atrium.app.ui.node
import atrium.app.ui.panel
import atrium.engine.SpeakerChannel

/**
 * One listening setup, edited. Under **← Back to setups** and its name:
 *
 * - **Sound**: the output mode, the renderer, head tracking and the calibration ([SoundSection]).
 * - **Room**, for speakers: its size and where the seat is. The walls and the seat are shared by every layout.
 * - **Speaker positions**, for speakers: the plan of the layout the output mode chose, with a panel for the
 *   speaker pressed (its bearing and distance from the seat, and **Test speaker**). Moving a speaker writes that
 *   layout's placement alone, so the others keep theirs.
 * - A footer: **Default setup** (this layout's speakers at the standard's places), **Discard changes** and
 *   **Save setup**, which is not offered until something changed. For the setup in use Save plays it at once, and
 *   the engine's refusal is written above the footer.
 *
 * Nothing is kept until Save. A new setup, which the list does not have yet, is kept by Save too.
 */
@Composable
internal fun SetupEditor(draft: SetupDraft, session: Session, wide: Boolean, onClose: () -> Unit) {
    val output = session.output
    val setup = draft.setup
    val muted = AtriumTokens.current.textMuted
    var failure by remember { mutableStateOf<String?>(null) }
    var testNote by remember { mutableStateOf<String?>(null) }
    var leaving by remember { mutableStateOf(false) }
    val speakerLayout = setup.outputMode.layout != null
    val playing = output.playing.takeIf { session.engine != null }
    val testReason = speakerTestReason(playing, draft.original, setup)

    Box(Modifier.fillMaxSize().panel("setup.editor", "Setup editor")) {
        Page(null, wide) {
            Spacer(Modifier.height(12.dp))
            ToolButton("← Back to setups", id = "setup.editor.back") { if (draft.edited) leaving = true else onClose() }
            Spacer(Modifier.height(20.dp))
            Label("Name")
            PaperField(setup.name, draft::rename, name = "Name", id = "setup.editor.name", modifier = Modifier.fillMaxWidth())

            Section("Sound")
            SoundSection(draft, session)

            if (speakerLayout) {
                Section("Room")
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    listOf(RoomField.Width, RoomField.Depth, RoomField.Height).forEach { field -> RoomNumber(draft, field, Modifier.weight(1f)) }
                }
                Spacer(Modifier.height(10.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    listOf(RoomField.SeatLeft, RoomField.SeatFront).forEach { field -> RoomNumber(draft, field, Modifier.weight(1f)) }
                    Spacer(Modifier.weight(1f))
                }
                Spacer(Modifier.height(8.dp))
                PaperText("The walls and listening seat are shared by every layout in this room.", AtriumType.Caption, muted)

                Section("Speaker positions")
                BoxWithConstraints(Modifier.fillMaxWidth()) {
                    val beside = maxWidth >= SideBySideFrom
                    val plan: @Composable (Modifier) -> Unit = { modifier ->
                        SpeakerPlan(
                            setup.room, setup.seat, draft.speakers, draft.selected,
                            onSelect = { channel -> draft.select(channel); testNote = null },
                            onMoveSpeaker = draft::moveSpeaker,
                            onMoveSeat = draft::moveSeat,
                            modifier = modifier,
                        )
                    }
                    val panel: @Composable (Modifier) -> Unit = { modifier ->
                        SpeakerPanel(
                            draft, testReason, testNote,
                            onTest = { channel -> testNote = output.testSpeaker(channel) ?: "Playing from the ${channel.label.lowercase()} speaker." },
                            modifier = modifier,
                        )
                    }
                    if (beside) {
                        Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                            plan(Modifier.weight(1f))
                            panel(Modifier.width(PanelWidth))
                        }
                    } else {
                        Column {
                            plan(Modifier)
                            Spacer(Modifier.height(16.dp))
                            panel(Modifier.fillMaxWidth())
                        }
                    }
                }
                Spacer(Modifier.height(6.dp))
                PaperText("Drag a speaker or the seat to move it.", AtriumType.Caption, muted)
            }

            failure?.let {
                Spacer(Modifier.height(16.dp))
                PaperText(it, AtriumType.Body, AtriumTokens.current.textError, modifier = Modifier.node(id = "setup.editor.failure"))
            }
            Spacer(Modifier.height(24.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                ToolButton(
                    "Default setup",
                    enabled = speakerLayout && setup.placedByHand(),
                    hint = when {
                        !speakerLayout -> "This setup has no speakers to place."
                        !setup.placedByHand() -> "The speakers already stand where the standard puts them."
                        else -> "Put this layout's speakers back at the standard's places."
                    },
                    id = "setup.editor.default",
                    onClick = draft::useDefaultSpeakers,
                )
                ToolButton("Discard changes", enabled = draft.edited, hint = "Nothing has changed.".takeIf { !draft.edited }, id = "setup.editor.discard") {
                    draft.discard()
                    failure = null
                    testNote = null
                }
                Spacer(Modifier.weight(1f))
                ToolButton(
                    "Save setup", strong = true, enabled = draft.changed && !output.saving,
                    hint = "Nothing has changed.".takeIf { !draft.changed },
                    id = "setup.editor.save",
                ) {
                    failure = draft.textRefusal()
                    if (failure == null) {
                        output.save(draft.setup, draft.original) { reason ->
                            failure = reason
                            if (reason == null) onClose()
                        }
                    }
                }
            }
        }
        if (leaving) {
            ConfirmSheet(
                "Discard your changes?", "${setup.name.ifBlank { "This setup" }} has changes that are not saved. Going back throws them away.", "Discard",
                idPrefix = "setup.editor.leave", onConfirm = { leaving = false; onClose() }, onCancel = { leaving = false },
            )
        }
    }
}

/** A room number: its label over a field of metres. */
@Composable
private fun RoomNumber(draft: SetupDraft, field: RoomField, modifier: Modifier) {
    Column(modifier) {
        PaperText(field.label, AtriumType.Label, AtriumTokens.current.textMuted)
        Spacer(Modifier.height(4.dp))
        PaperField(
            draft.text(field), { draft.type(field, it) }, name = field.label, id = "setup.editor.room.${field.id}",
            modifier = Modifier.fillMaxWidth(), keyboardType = KeyboardType.Decimal,
        )
    }
}

/**
 * The side panel of the speaker pressed on the plan: its name, **Bearing** (degrees from straight ahead, to the
 * right positive) and **Distance** (metres from the ears) as fields that move it, where it stands in words, and
 * **Test speaker**: a short sound from it alone. [testReason] is why the test cannot be heard now, written under
 * the button; [note] is what the last test said.
 */
@Composable
private fun SpeakerPanel(draft: SetupDraft, testReason: String?, note: String?, onTest: (SpeakerChannel) -> Unit, modifier: Modifier) {
    val muted = AtriumTokens.current.textMuted
    val channel = draft.selected
    Column(modifier) {
        if (channel == null) {
            PaperText("This layout has no speakers.", AtriumType.Caption, muted)
            return
        }
        PaperText("${channel.label} speaker", AtriumType.Heading, weight = FontWeight.Bold, modifier = Modifier.node(id = "setup.editor.speaker-name"))
        draft.bearing()?.let { bearing ->
            PaperText(bearingText(bearing), AtriumType.Body, muted, modifier = Modifier.padding(top = 2.dp).node(id = "setup.editor.readout"))
        }
        Spacer(Modifier.height(14.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Column(Modifier.weight(1f)) {
                PaperText("Bearing (°)", AtriumType.Label, muted)
                Spacer(Modifier.height(4.dp))
                PaperField(draft.bearingText(), draft::typeBearing, name = "Bearing", id = "setup.editor.bearing", modifier = Modifier.fillMaxWidth(), keyboardType = KeyboardType.Decimal)
            }
            Column(Modifier.weight(1f)) {
                PaperText("Distance (m)", AtriumType.Label, muted)
                Spacer(Modifier.height(4.dp))
                PaperField(draft.distanceText(), draft::typeDistance, name = "Distance", id = "setup.editor.distance", modifier = Modifier.fillMaxWidth(), keyboardType = KeyboardType.Decimal)
            }
        }
        Spacer(Modifier.height(14.dp))
        ToolButton("Test speaker", enabled = testReason == null, hint = testReason, id = "setup.editor.test") { onTest(channel) }
        Spacer(Modifier.height(8.dp))
        PaperText(
            note ?: testReason ?: "A short bird call, and a soft low pulse for the subwoofer.",
            AtriumType.Caption, muted, modifier = Modifier.node(id = "setup.editor.test-note"),
        )
    }
}

/** From this width the side panel stands beside the plan; narrower, under it. */
private val SideBySideFrom = 560.dp

/** How wide the side panel is beside the plan. */
private val PanelWidth = 230.dp
