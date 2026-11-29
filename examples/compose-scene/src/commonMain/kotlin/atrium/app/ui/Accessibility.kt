package atrium.app.ui

import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsPropertyKey
import androidx.compose.ui.semantics.SemanticsPropertyReceiver
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTag

/*
 * What the app says about itself to anything that reads its semantics: a screen reader, a test, and
 * the control channel's `ui.inspect`. Compose already says a control's role, its text, whether it is
 * selected or on; these add what a drawn surface and a list of rows need. A node's id is its test
 * tag and its name its content description, so one place says both for all three readers.
 */

/**
 * What a node is where Compose's own roles say too little: `map`, `pin`, `row`, `panel` or
 * `screen`. A node without one is described by its role.
 */
internal val NodeKind = SemanticsPropertyKey<String>("AtriumKind")

/** Whether what a node stands for is silenced, which a row or a pin shows by its colour alone. */
internal val NodeMuted = SemanticsPropertyKey<Boolean>("AtriumMuted")

/** `light` or `dark`: how a screen is drawn, as the colours it was composed with say. */
internal val NodeTheme = SemanticsPropertyKey<String>("AtriumTheme")

internal var SemanticsPropertyReceiver.nodeKind by NodeKind
internal var SemanticsPropertyReceiver.nodeMuted by NodeMuted
internal var SemanticsPropertyReceiver.nodeTheme by NodeTheme

/**
 * Say what this is: [id] (stable, so a script can come back to it), [name] (it starts with the
 * label a person sees, and no other node has it), [kind] where the role is too little, and
 * whether it is [selected] or [muted], where that is so. Anything left null is left as it is.
 */
internal fun Modifier.node(
    id: String? = null,
    name: String? = null,
    kind: String? = null,
    selected: Boolean? = null,
    muted: Boolean? = null,
): Modifier = semantics {
    if (id != null) testTag = id
    if (name != null) contentDescription = name
    if (kind != null) nodeKind = kind
    if (selected != null) this.selected = selected
    if (muted != null) nodeMuted = muted
}

/**
 * A part of the window with an id of its own (`panel.layers`), which `ui.inspect` can be limited
 * to. Unless [name] says otherwise it is the id's last word and "panel": "Layers panel".
 */
internal fun Modifier.panel(id: String, name: String = id.substringAfterLast('.').replaceFirstChar { it.uppercase() } + " panel"): Modifier =
    node(id = id, name = name, kind = "panel")
