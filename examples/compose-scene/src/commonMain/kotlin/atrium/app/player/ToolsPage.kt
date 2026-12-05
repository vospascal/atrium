package atrium.app.player

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import atrium.app.AgentControl
import atrium.app.editor.ToolButton
import atrium.app.ui.AtriumShape
import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType
import atrium.app.ui.PaperText
import atrium.app.ui.node
import androidx.compose.foundation.background

/**
 * The tools around the player: the scene editor, and where the platform offers [control], the switch that
 * lets a program on this computer inspect and drive the app. It must be there with nothing playing. [onBack]
 * is the phone's way back to the Settings list.
 */
@Composable
internal fun ToolsPage(control: AgentControl?, wide: Boolean, onEdit: () -> Unit, onBack: () -> Unit) {
    Page("Tools", wide, onBack) {
        Section("Scene editor")
        ToolButton("Open editor ↗", id = "tools.editor", onClick = onEdit)
        Spacer(Modifier.height(10.dp))
        PaperText("Edit the scene that plays, or open another, with or without sound.", AtriumType.Caption, AtriumTokens.current.textMuted)

        if (control != null) {
            Section("Agent control")
            Checkbox("Agent control", checked = control.port != null, id = "tools.agent") { control.turn(it) }
            Spacer(Modifier.height(10.dp))
            val listening = control.port?.let { "Listening on 127.0.0.1:$it" }
            if (listening != null) {
                PaperText(listening, AtriumType.BodyLarge, modifier = Modifier.node(id = "tools.agent.port"))
                Spacer(Modifier.height(4.dp))
            }
            PaperText(
                control.failure ?: if (listening != null) {
                    "A program on this computer can see and drive the app."
                } else {
                    "Lets a program on this computer inspect, click and screenshot the app, and edit what plays. Off until switched on."
                },
                AtriumType.Caption,
                AtriumTokens.current.textMuted,
            )
        }
    }
}

/** A box that is ticked when [checked], with its [label] beside it; pressing either turns it. */
@Composable
private fun Checkbox(label: String, checked: Boolean, id: String, onChange: (Boolean) -> Unit) {
    val tokens = AtriumTokens.current
    val shape = RoundedCornerShape(AtriumShape.Mark)
    Row(
        Modifier.toggleable(value = checked, role = Role.Checkbox, onValueChange = onChange).node(id = id, name = label),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier.size(22.dp).border(1.5.dp, tokens.text, shape).background(if (checked) tokens.controlFill else tokens.surface, shape),
            contentAlignment = Alignment.Center,
        ) {
            if (checked) PaperText("✓", AtriumType.Body, tokens.onControlFill)
        }
        Spacer(Modifier.width(10.dp))
        PaperText(label, AtriumType.BodyLarge)
    }
}
