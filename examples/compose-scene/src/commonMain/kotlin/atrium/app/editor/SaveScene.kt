package atrium.app.editor

import atrium.app.ui.hinted
import atrium.app.ui.Hint
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

import atrium.app.ui.AtriumShape

import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import atrium.engine.SceneFile
import atrium.engine.listScenes
import atrium.app.ui.node
import atrium.app.ui.PaperText
import atrium.app.session.Session
import atrium.app.ui.Sheet

/**
 * The file a scene called [title] is saved to: its name in lower case, with a
 * dash for every run of other characters. "Meadow at dusk" becomes
 * `meadow-at-dusk`.
 */
internal fun fileNameFor(title: String): String =
    title.lowercase()
        .replace(Regex("[^a-z0-9]+"), "-")
        .trim('-')
        .ifEmpty { "untitled" }

/** What happens when a scene called [title] is saved into [scenes]. */
internal sealed interface SaveTarget {
    val path: String

    /** No file of that name yet. */
    data class New(override val path: String) : SaveTarget

    /** A file the editor wrote before: saving replaces it. */
    data class Replaces(override val path: String) : SaveTarget

    /** A hand-written file. It keeps its comments, so it is never saved over. */
    data class HandWritten(override val path: String) : SaveTarget
}

internal fun saveTarget(title: String, directory: String, scenes: List<SceneFile>): SaveTarget {
    val path = "$directory/${fileNameFor(title)}.yaml"
    val existing = scenes.firstOrNull { it.path == path } ?: return SaveTarget.New(path)
    return if (existing.savedByEditor) SaveTarget.Replaces(path) else SaveTarget.HandWritten(path)
}

/**
 * Asks for a name and saves the playing scene under it, in the folder [scene]
 * came from. It starts from the scene's own title, so a hand-written scene is
 * saved as a copy beside it.
 */
@Composable
internal fun SaveAsDialog(scene: SceneFile, session: Session, onDone: () -> Unit) {
    val directory = scene.path.substringBeforeLast('/', ".")
    val scenes = remember(directory) { runCatching { listScenes(directory) }.getOrDefault(emptyList()) }
    // A new scene starts from its own title ("Untitled listening session"); a hand-written one is saved as a copy.
    val new = session.request?.new != null
    var title by remember { mutableStateOf(if (scene.savedByEditor || new) scene.title else "${scene.title} edit") }
    val target = saveTarget(title, directory, scenes)
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    val save = {
        if (target !is SaveTarget.HandWritten && title.isNotBlank()) {
            session.save(target.path, title.trim())
            if (session.saveFailure == null) onDone()
        }
    }

    Sheet {
            PaperText("Save as", AtriumType.Headline, weight = FontWeight.Bold)
            Spacer(Modifier.height(16.dp))
            PaperText("NAME", AtriumType.Label, AtriumTokens.current.textMuted, FontWeight.SemiBold, spacing = 2f)
            Spacer(Modifier.height(6.dp))
            BasicTextField(
                title,
                onValueChange = { title = it },
                singleLine = true,
                textStyle = TextStyle(color = AtriumTokens.current.text, fontSize = AtriumType.Heading),
                cursorBrush = SolidColor(AtriumTokens.current.text),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { save() }),
                modifier = Modifier.fillMaxWidth()
                    .focusRequester(focus)
                    .border(1.dp, AtriumTokens.current.text, RoundedCornerShape(AtriumShape.Control))
                    .padding(horizontal = 12.dp, vertical = 10.dp),
            )
            Spacer(Modifier.height(8.dp))
            PaperText(
                when (target) {
                    is SaveTarget.New -> target.path
                    is SaveTarget.Replaces -> "${target.path} · replaces the earlier save"
                    is SaveTarget.HandWritten -> "${target.path} is written by hand. Pick another name."
                },
                AtriumType.Caption,
                if (target is SaveTarget.HandWritten) AtriumTokens.current.text else AtriumTokens.current.textMuted,
            )
            session.saveFailure?.let {
                Spacer(Modifier.height(8.dp))
                PaperText(it, AtriumType.Caption, AtriumTokens.current.text)
            }
            Spacer(Modifier.height(20.dp))
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Spacer(Modifier.weight(1f))
                ToolButton("Cancel", onClick = onDone)
                Spacer(Modifier.width(8.dp))
                ToolButton("Save", strong = true, enabled = target !is SaveTarget.HandWritten && title.isNotBlank(), onClick = save)
            }
    }
}

/**
 * A button in a tool bar: a label in a thin frame. [strong] fills it, for the
 * one action a bar or a dialog is for. [name] is what anything reading the window calls it
 * where the label is a symbol or carries one ("❚❚  Pause", "−"). [id] is the one a script
 * comes back to. [hint] is said beside it when the
 * pointer rests on it: what it would do, or when it is not [enabled] why not (see [Hint]).
 */
@Composable
internal fun ToolButton(label: String, strong: Boolean = false, enabled: Boolean = true, name: String? = null, hint: String? = null, id: String? = null, onClick: () -> Unit) {
    val shape = RoundedCornerShape(AtriumShape.Control)
    val ink = if (enabled) AtriumTokens.current.text else AtriumTokens.current.textDisabled
    Hint(hint) {
        Box(
            Modifier.border(1.dp, ink, shape)
                .background(if (strong && enabled) AtriumTokens.current.controlFill else AtriumTokens.current.surface, shape)
                .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
                .node(id = id, name = name)
                .hinted(hint)
                .padding(horizontal = 12.dp, vertical = 6.dp),
        ) {
            PaperText(label, AtriumType.Body, if (strong && enabled) AtriumTokens.current.onControlFill else ink, FontWeight.SemiBold, singleLine = true)
        }
    }
}
