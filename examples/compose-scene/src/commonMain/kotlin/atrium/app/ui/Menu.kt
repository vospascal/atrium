package atrium.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties

/*
 * Menus: a list of choices that opens under what was pressed and closes on a choice, on Escape or on a
 * press anywhere else. [DropdownMenu] is the list, [MenuItem] a row of it. [DropdownCard] is a compact
 * card that opens one (a value with its label above, as Now playing's Play on and Listening setup are), and
 * [MoreButton] the three dots that open the menu of a row.
 */

/**
 * The menu under the part of the window it is called in (a [Box] holding the thing that opened it): left
 * edges together, or right edges with [alignEnd]. It keeps inside the window, and goes above where there
 * is no room below. [width] is at least how wide it is drawn.
 */
@Composable
internal fun DropdownMenu(onDismiss: () -> Unit, alignEnd: Boolean = false, width: Dp = 180.dp, content: @Composable ColumnScope.() -> Unit) {
    val tokens = AtriumTokens.current
    val shape = RoundedCornerShape(AtriumShape.Control)
    Popup(
        popupPositionProvider = remember(alignEnd) { BelowTheAnchor(alignEnd) },
        onDismissRequest = onDismiss,
        properties = PopupProperties(focusable = true),
    ) {
        Column(
            Modifier.widthIn(min = width, max = 420.dp).heightIn(max = 420.dp)
                .background(tokens.surface, shape)
                .border(1.dp, tokens.controlOutline, shape)
                .verticalScroll(rememberScrollState())
                .padding(vertical = 4.dp),
            content = content,
        )
    }
}

/** Under the anchor, its left (or right) edge level with the menu's; above it when the window ends first; always inside the window. */
private class BelowTheAnchor(private val alignEnd: Boolean) : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
        val left = if (alignEnd) anchorBounds.right - popupContentSize.width else anchorBounds.left
        val x = left.coerceIn(0, (windowSize.width - popupContentSize.width).coerceAtLeast(0))
        val y = if (anchorBounds.bottom + popupContentSize.height <= windowSize.height) {
            anchorBounds.bottom
        } else {
            (anchorBounds.top - popupContentSize.height).coerceAtLeast(0)
        }
        return IntOffset(x, y)
    }
}

/**
 * One row of a menu. A row that is not [enabled] is drawn faint and says why in [reason], in words under its
 * label (so a person without a pointer reads it) and as the node's state description. [selected] marks the
 * choice in force. [caption] is a few words about the row under its label, and the state description of a row
 * that is enabled.
 */
@Composable
internal fun MenuItem(
    label: String,
    onClick: () -> Unit,
    enabled: Boolean = true,
    selected: Boolean = false,
    caption: String? = null,
    reason: String? = null,
    id: String? = null,
    name: String? = null,
) {
    val tokens = AtriumTokens.current
    val hover = remember { MutableInteractionSource() }
    val hovered by hover.collectIsHoveredAsState()
    val ink = if (enabled) tokens.text else tokens.textDisabled
    // What is written under the label is also its state description: the row's name is its label alone, so a reader of the
    // window gets the words (why it is faint, or what it is) from there, as a person without a pointer gets them from the text.
    val note = reason.takeIf { !enabled } ?: caption
    Row(
        Modifier.fillMaxWidth()
            .background(if (hovered && enabled) tokens.rowHover else tokens.surface)
            .hoverable(hover)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .node(id = id, name = name ?: label, selected = selected)
            .hinted(note)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Column(Modifier.weight(1f)) {
            PaperText(label, AtriumType.Body, ink, if (selected) FontWeight.Bold else FontWeight.Normal, singleLine = true)
            if (note != null) PaperText(note, AtriumType.Label, tokens.textMuted)
        }
        if (selected) PaperText("✓", AtriumType.Body, ink)
    }
}

/** A thin line between two groups of rows. */
@Composable
internal fun MenuDivider() {
    Box(Modifier.fillMaxWidth().padding(vertical = 4.dp).height(1.dp).background(AtriumTokens.current.divider))
}

/**
 * A compact card that opens a menu under it: [label] small above the [value] chosen, a small arrow at the
 * right. [content] is the menu's rows, and gets a function that closes it. [onOpen] is called each time it
 * opens (to look for what the menu lists). Anything reading the window gets it as "[label]: [value]".
 */
@Composable
internal fun DropdownCard(
    label: String,
    value: String,
    id: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    onOpen: () -> Unit = {},
    content: @Composable ColumnScope.(close: () -> Unit) -> Unit,
) {
    val tokens = AtriumTokens.current
    val shape = RoundedCornerShape(AtriumShape.Control)
    var open by remember { mutableStateOf(false) }
    var wide by remember { mutableStateOf(0) }
    val density = LocalDensity.current
    LaunchedEffect(open) { if (open) onOpen() }
    Box(modifier.onSizeChanged { wide = it.width }) {
        Row(
            Modifier.fillMaxWidth()
                .border(1.dp, if (enabled) tokens.controlOutline else tokens.textDisabled, shape)
                .background(tokens.surface, shape)
                .clickable(enabled = enabled, role = Role.DropdownList) { open = !open }
                .node(id = id, name = "$label: $value")
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                PaperText(label.uppercase(), AtriumType.Annotation, tokens.textMuted, FontWeight.SemiBold, spacing = 1.5f, singleLine = true)
                PaperText(value, AtriumType.BodyLarge, tokens.text, FontWeight.SemiBold, singleLine = true)
            }
            PaperText("▾", AtriumType.Body, tokens.textMuted, modifier = Modifier.padding(start = 8.dp))
        }
        if (open) {
            DropdownMenu(onDismiss = { open = false }, width = with(density) { wide.toDp() }) { content { open = false } }
        }
    }
}

/**
 * The three dots at the end of a row, which open the row's menu: [content] is its rows, and gets a function
 * that closes it. [name] says whose menu it is ("More actions for Desk").
 */
@Composable
internal fun MoreButton(name: String, id: String, content: @Composable ColumnScope.(close: () -> Unit) -> Unit) {
    val tokens = AtriumTokens.current
    val shape = RoundedCornerShape(AtriumShape.Control)
    var open by remember { mutableStateOf(false) }
    Box {
        Box(
            Modifier.border(1.dp, tokens.text, shape)
                .background(tokens.surface, shape)
                .clickable(role = Role.Button) { open = !open }
                .node(id = id, name = name)
                .padding(horizontal = 12.dp, vertical = 6.dp),
        ) {
            PaperText("⋯", AtriumType.Body, tokens.text, FontWeight.SemiBold, singleLine = true)
        }
        if (open) DropdownMenu(onDismiss = { open = false }, alignEnd = true) { content { open = false } }
    }
}
