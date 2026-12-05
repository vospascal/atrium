package atrium.app.editor

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import atrium.app.ui.AtriumShape
import atrium.app.ui.AtriumSize
import atrium.app.ui.AtriumSpace
import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType
import atrium.app.ui.PaperText
import atrium.app.ui.hinted
import atrium.app.ui.listRow
import atrium.app.ui.node
import atrium.app.ui.panel

/**
 * The editor's command palette, over everything else: a search field with the keys and, under it, the
 * [actions] that answer what is typed, each with its shortcut. Up and Down move the highlight, Enter
 * (or a click) runs the highlighted row through [onRun], Escape or a click outside calls [onClose]. A
 * row that cannot run is drawn faint with its reason and does nothing when pressed.
 *
 * The editor's own keys are off while this is open: it takes the keys for the field, so Space and a
 * letter typed here are letters.
 */
@Composable
internal fun CommandPalette(actions: List<EditorAction>, onRun: (EditorAction) -> Unit, onClose: () -> Unit) {
    var query by remember { mutableStateOf("") }
    val matches = filterActions(actions, query)
    // Each new query starts at the first row that can run, so Enter does something.
    var highlight by remember(query) { mutableIntStateOf(firstEnabled(matches)) }
    val at = highlight.coerceIn(0, (matches.size - 1).coerceAtLeast(0))
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }

    Box(
        Modifier.fillMaxSize().background(AtriumTokens.current.scrim).pointerInput(Unit) { detectTapGestures { onClose() } },
        contentAlignment = Alignment.TopCenter,
    ) {
        Column(
            Modifier.padding(top = 72.dp).width(520.dp)
                .background(AtriumTokens.current.surface, RoundedCornerShape(AtriumShape.Sheet))
                .border(1.dp, AtriumTokens.current.divider, RoundedCornerShape(AtriumShape.Sheet))
                .panel("panel.palette", "Command palette")
                // A press on the sheet is not one outside it.
                .pointerInput(Unit) { detectTapGestures { } }
                .padding(AtriumSpace.PanelEdge),
        ) {
            BasicTextField(
                query,
                onValueChange = { query = it },
                singleLine = true,
                textStyle = TextStyle(color = AtriumTokens.current.text, fontSize = AtriumType.Heading),
                cursorBrush = SolidColor(AtriumTokens.current.text),
                decorationBox = { field ->
                    Box {
                        if (query.isEmpty()) PaperText("Type a command", AtriumType.Heading, AtriumTokens.current.textMuted, singleLine = true)
                        field()
                    }
                },
                modifier = Modifier.fillMaxWidth()
                    .focusRequester(focus)
                    .node(id = "palette.field", name = "Command")
                    .border(1.dp, AtriumTokens.current.text, RoundedCornerShape(AtriumShape.Control))
                    .padding(horizontal = 12.dp, vertical = 10.dp)
                    .onPreviewKeyEvent { event ->
                        if (event.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
                        when (event.key) {
                            Key.DirectionDown -> highlight = nextHighlight(at, matches.size, 1)
                            Key.DirectionUp -> highlight = nextHighlight(at, matches.size, -1)
                            Key.Enter, Key.NumPadEnter -> matches.getOrNull(at)?.takeIf { it.enabled }?.let(onRun)
                            Key.Escape -> onClose()
                            else -> return@onPreviewKeyEvent false
                        }
                        true
                    },
            )
            Spacer(Modifier.height(8.dp))
            if (matches.isEmpty()) {
                PaperText("No command matches “${query.trim()}”.", AtriumType.Body, AtriumTokens.current.textMuted, modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp))
            } else {
                Column(Modifier.fillMaxWidth().heightIn(max = 360.dp).verticalScroll(rememberScrollState())) {
                    matches.forEachIndexed { row, action -> PaletteRow(row, action, highlighted = row == at, onRun) }
                }
            }
        }
    }
}

@Composable
private fun PaletteRow(row: Int, action: EditorAction, highlighted: Boolean, onRun: (EditorAction) -> Unit) {
    val ink = if (action.enabled) AtriumTokens.current.text else AtriumTokens.current.textDisabled
    val visible = remember { BringIntoViewRequester() }
    LaunchedEffect(highlighted) { if (highlighted) visible.bringIntoView() }
    Row(
        Modifier.fillMaxWidth().heightIn(min = AtriumSize.MinimumTarget)
            .listRow(row, selected = highlighted)
            .clickable(enabled = action.enabled, role = Role.Button) { onRun(action) }
            .node(id = "palette.action.${action.id}", name = action.rowName, selected = highlighted)
            .hinted(action.reason)
            .bringIntoViewRequester(visible)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            PaperText(action.label, AtriumType.Body, ink, FontWeight.SemiBold, singleLine = true)
            action.reason?.let { PaperText(it, AtriumType.Label, AtriumTokens.current.textMuted, singleLine = true) }
        }
        action.shortcut?.let {
            Spacer(Modifier.width(12.dp))
            PaperText(it.text, AtriumType.Body, if (action.enabled) AtriumTokens.current.textMuted else AtriumTokens.current.textDisabled, singleLine = true)
        }
    }
}
