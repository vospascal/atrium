package atrium.app.player

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import atrium.app.editor.ToolButton
import atrium.app.session.Session
import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType
import atrium.app.ui.Chip
import atrium.app.ui.MenuItem
import atrium.app.ui.MoreButton
import atrium.app.ui.PaperField
import atrium.app.ui.PaperText
import atrium.app.ui.Sheet
import atrium.app.ui.node
import atrium.engine.ListeningSetup
import atrium.engine.OutputMode
import atrium.engine.setupForHeadphones
import atrium.engine.setupForSpeakers

/** What a list's dialog is about: a new setup, a setup to call something else, or one to forget. */
private sealed interface SetupDialog {
    data object New : SetupDialog
    data class Rename(val name: String) : SetupDialog
    data class Delete(val name: String) : SetupDialog
}

/**
 * The listening setups: a list with **New setup** on its right, and a row for each with what it is ("Room
 * speakers · 5.1 · In use"), **Edit**, and a menu of three dots (Rename, Duplicate, Delete; Delete is not
 * offered for the setup in use, and says why). Editing one replaces the list with its editor; [editing] is the
 * draft open, or null for the list, and [onEditing] opens and closes it. [onBack] is the phone's way back to the
 * Settings list.
 */
@Composable
internal fun RoomSetup(session: Session, wide: Boolean, editing: SetupDraft?, onEditing: (SetupDraft?) -> Unit, onBack: () -> Unit) {
    if (editing != null) {
        SetupEditor(editing, session, wide, onClose = { onEditing(null) })
        return
    }
    val output = session.output
    var dialog by remember { mutableStateOf<SetupDialog?>(null) }
    Box(Modifier.fillMaxSize()) {
        Page("Room setup", wide, onBack) {
            Row(Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                PaperText("Listening setups", AtriumType.Headline, weight = FontWeight.Bold, modifier = Modifier.weight(1f))
                ToolButton("New setup", strong = true, id = "setups.new") { dialog = SetupDialog.New }
            }
            PaperText(
                "How it should sound: headphones, or speakers in a room. Choose one on Now playing.",
                AtriumType.Caption, AtriumTokens.current.textMuted,
            )
            Spacer(Modifier.height(12.dp))
            output.setups.forEach { setup ->
                val inUse = setup.name == output.selected.name
                Row(
                    Modifier.fillMaxWidth().node(id = "setups.row.${setup.name}", name = setup.name, selected = inUse).padding(vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Column(Modifier.weight(1f)) {
                        PaperText(setup.name, AtriumType.Headline, weight = FontWeight.Bold)
                        PaperText(setupSummary(setup, inUse), AtriumType.BodyLarge, AtriumTokens.current.textMuted, modifier = Modifier.node(id = "setups.summary.${setup.name}"))
                    }
                    ToolButton("Edit", id = "setups.edit.${setup.name}", name = "Edit ${setup.name}") {
                        onEditing(SetupDraft(setup, original = setup.name))
                    }
                    MoreButton(name = "More actions for ${setup.name}", id = "setups.more.${setup.name}") { close ->
                        MenuItem("Rename", id = "setups.rename.${setup.name}", onClick = { close(); dialog = SetupDialog.Rename(setup.name) })
                        MenuItem("Duplicate", id = "setups.duplicate.${setup.name}", onClick = { close(); output.duplicate(setup.name) })
                        val refusal = output.deleteRefusal(setup.name)
                        MenuItem(
                            "Delete", enabled = refusal == null, reason = refusal, id = "setups.delete.${setup.name}",
                            onClick = { close(); dialog = SetupDialog.Delete(setup.name) },
                        )
                    }
                }
                Box(Modifier.fillMaxWidth().height(1.dp).background(AtriumTokens.current.divider))
            }
        }
        when (val asked = dialog) {
            null -> Unit
            SetupDialog.New -> NewSetupSheet(
                taken = output.setups.map { it.name },
                onCreate = { setup ->
                    dialog = null
                    onEditing(SetupDraft(setup, original = null))
                },
                onCancel = { dialog = null },
            )
            is SetupDialog.Rename -> RenameSheet(
                asked.name,
                onRename = { to -> output.rename(asked.name, to).also { if (it == null) dialog = null } },
                onCancel = { dialog = null },
            )
            is SetupDialog.Delete -> ConfirmSheet(
                "Delete ${asked.name}?", "The setup is forgotten, with its room and where its speakers stand.", "Delete", idPrefix = "setups.delete-ask",
                onConfirm = { output.delete(asked.name); dialog = null }, onCancel = { dialog = null },
            )
        }
    }
}

/** The dialog for a new setup: headphones or room speakers, and a name; Create opens its editor. */
@Composable
private fun NewSetupSheet(taken: List<String>, onCreate: (ListeningSetup) -> Unit, onCancel: () -> Unit) {
    var headphones by remember { mutableStateOf(false) }
    var name by remember { mutableStateOf(uniqueName(SpeakersName, taken)) }
    var typed by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }
    fun kind(chosen: Boolean) {
        headphones = chosen
        if (!typed) name = uniqueName(if (chosen) HeadphonesName else SpeakersName, taken)
    }
    Sheet(width = 460.dp) {
        PaperText("New setup", AtriumType.Headline, weight = FontWeight.Bold)
        Spacer(Modifier.height(12.dp))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Chip("Headphones", selected = headphones, id = "setups.new.headphones") { kind(true) }
            Chip("Room speakers", selected = !headphones, id = "setups.new.speakers") { kind(false) }
        }
        Spacer(Modifier.height(8.dp))
        PaperText(
            if (headphones) "Two ears, rendered binaurally; the room plays no part." else "Speakers in a room: a layout from stereo to 5.1, placed where they stand.",
            AtriumType.Caption, AtriumTokens.current.textMuted,
        )
        Spacer(Modifier.height(16.dp))
        PaperText("Name", AtriumType.Label, AtriumTokens.current.textMuted)
        Spacer(Modifier.height(4.dp))
        PaperField(name, { name = it; typed = true }, name = "Name", id = "setups.new.name", modifier = Modifier.fillMaxWidth())
        failure?.let {
            Spacer(Modifier.height(10.dp))
            PaperText(it, AtriumType.Caption, AtriumTokens.current.textError, modifier = Modifier.node(id = "setups.new.failure"))
        }
        Spacer(Modifier.height(20.dp))
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Spacer(Modifier.weight(1f))
            ToolButton("Cancel", id = "setups.new.cancel", onClick = onCancel)
            ToolButton("Create", strong = true, id = "setups.new.create") {
                failure = when {
                    name.isBlank() -> "Name the setup."
                    name in taken -> "Another setup is called $name."
                    else -> null
                }
                if (failure == null) {
                    onCreate(if (headphones) setupForHeadphones(name) else setupForSpeakers(name, OutputMode.STEREO, NewRoom))
                }
            }
        }
    }
}

/** The dialog that calls a setup something else. [onRename] says why not, or null when it is done. */
@Composable
private fun RenameSheet(name: String, onRename: (String) -> String?, onCancel: () -> Unit) {
    var text by remember { mutableStateOf(name) }
    var failure by remember { mutableStateOf<String?>(null) }
    Sheet(width = 460.dp) {
        PaperText("Rename $name", AtriumType.Headline, weight = FontWeight.Bold)
        Spacer(Modifier.height(12.dp))
        PaperField(text, { text = it }, name = "Name", id = "setups.rename.name", modifier = Modifier.fillMaxWidth(), onDone = { failure = onRename(text) })
        failure?.let {
            Spacer(Modifier.height(10.dp))
            PaperText(it, AtriumType.Caption, AtriumTokens.current.textError, modifier = Modifier.node(id = "setups.rename.failure"))
        }
        Spacer(Modifier.height(20.dp))
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Spacer(Modifier.weight(1f))
            ToolButton("Cancel", id = "setups.rename.cancel", onClick = onCancel)
            ToolButton("Rename", strong = true, id = "setups.rename.confirm") { failure = onRename(text) }
        }
    }
}

private const val SpeakersName = "Living room"
private const val HeadphonesName = "Headphones"
