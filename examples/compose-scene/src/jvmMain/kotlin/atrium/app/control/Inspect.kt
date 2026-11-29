package atrium.app.control

import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsOwner
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.state.ToggleableState
import atrium.app.ui.NodeKind
import atrium.app.ui.NodeMuted
import atrium.app.ui.NodeTheme
import atrium.engine.UiException

/** Where a node is in the window, in dp from its top left. */
internal data class NodeRect(val x: Double, val y: Double, val width: Double, val height: Double) {
    val centreX: Double get() = x + width / 2
    val centreY: Double get() = y + height / 2

    fun contains(pointX: Double, pointY: Double) = pointX >= x && pointX <= x + width && pointY >= y && pointY <= y + height

    val area: Double get() = width * height
}

/** What a node says about itself besides its role; each is null where it means nothing for it. */
internal data class NodeState(
    val selected: Boolean? = null,
    val muted: Boolean? = null,
    /** On or off, for a switch. */
    val checked: Boolean? = null,
    /** A slider's value, in the numbers its label shows. */
    val value: Double? = null,
    /** What the node says in words about its state ("Folded"), where it does. */
    val detail: String? = null,
)

/** One thing in the window a program can read or press. */
internal data class InspectedNode(
    val id: String,
    val role: String,
    val name: String,
    val enabled: Boolean,
    val state: NodeState,
    val rect: NodeRect,
    val actions: List<String>,
)

/** The window as `ui.inspect` reports it. */
internal data class Inspection(
    val widthDp: Double,
    val heightDp: Double,
    val scale: Double,
    val theme: String?,
    val screen: String?,
    val panel: String?,
    val focus: String?,
    val nodes: List<InspectedNode>,
    /** The ids a request can limit itself to, in the order they appear. */
    val panels: List<String>,
) {
    fun toJson(): Map<String, Any?> = mapOf(
        "window" to mapOf("width" to widthDp, "height" to heightDp, "scale" to scale),
        "theme" to theme,
        "screen" to screen,
        "panel" to panel,
        "focus" to focus,
        "nodes" to nodes.map { node ->
            val state = linkedMapOf<String, Any?>()
            node.state.selected?.let { state["selected"] = it }
            node.state.muted?.let { state["muted"] = it }
            node.state.checked?.let { state["checked"] = it }
            node.state.value?.let { state["value"] = it }
            node.state.detail?.let { state["detail"] = it }
            mapOf(
                "id" to node.id,
                "role" to node.role,
                "name" to node.name,
                "enabled" to node.enabled,
                "state" to state,
                "rect" to mapOf("x" to node.rect.x, "y" to node.rect.y, "width" to node.rect.width, "height" to node.rect.height),
                "actions" to node.actions,
            )
        },
    )
}

/** A node of the semantics tree with what the report needs of it, before ids are given. */
private class Raw(
    val parent: Int,
    val tag: String?,
    val kind: String?,
    val role: String,
    val name: String,
    val interesting: Boolean,
    val focused: Boolean,
    val enabled: Boolean,
    val state: NodeState,
    val rect: NodeRect?,
    val actions: List<String>,
    val theme: String?,
)

/**
 * The window's accessibility tree as data: every node that has a test tag, a role, an action, a kind or
 * text, and is drawn (a node scrolled out of sight or clipped away is not listed). It reads the merged
 * tree, the one a screen reader gets, where a button's label is its text and a row holds the
 * text of its parts. With [panel] only the nodes inside the part of the window with that id.
 */
internal fun inspect(owners: Collection<SemanticsOwner>, scale: Float, widthDp: Float, heightDp: Float, panel: String?): Inspection {
    val raws = mutableListOf<Raw>()
    fun walk(node: SemanticsNode, parent: Int) {
        val index = raws.size
        raws += read(node, parent, scale)
        node.children.forEach { walk(it, index) }
    }
    owners.forEach { walk(it.rootSemanticsNode, -1) }

    val panels = raws.filter { it.tag != null && (it.kind == "panel" || it.kind == "map") }.map { it.tag!! }.distinct()
    // Whether each node is inside the part asked for (or is it): parents come before their children.
    val within = BooleanArray(raws.size) { true }
    if (panel != null) {
        val root = raws.indexOfFirst { it.tag == panel }
        if (root < 0) throw UiException.Failed("there is no part of the window called `$panel` now; the parts shown are ${panels.joinToString(", ").ifEmpty { "none" }}")
        raws.forEachIndexed { index, raw -> within[index] = index == root || (raw.parent >= 0 && within[raw.parent]) }
    }

    val listed = raws.indices.filter { index ->
        val raw = raws[index]
        raw.interesting && raw.rect != null && within[index]
    }
    val ids = idsFor(listed.map { raws[it] })
    val idOf = listed.zip(ids).toMap()
    val nodes = listed.map { index ->
        val raw = raws[index]
        InspectedNode(idOf.getValue(index), raw.role, raw.name, raw.enabled, raw.state, raw.rect!!, raw.actions)
    }

    // Focus is the node that has it, or the nearest listed one around it: the editor's own surface is focused, and names nothing.
    val focus = raws.indices.firstOrNull { raws[it].focused }?.let { focused ->
        generateSequence(focused) { raws[it].parent.takeIf { parent -> parent >= 0 } }.firstNotNullOfOrNull { idOf[it] }
    }
    val screen = raws.firstOrNull { it.kind == "screen" }
    return Inspection(
        widthDp.toDouble(), heightDp.toDouble(), scale.toDouble(),
        screen?.theme, screen?.tag?.removePrefix("screen."), panel, focus, nodes, panels,
    )
}

private fun read(node: SemanticsNode, parent: Int, scale: Float): Raw {
    val config = node.config
    val tag = config.getOrNull(SemanticsProperties.TestTag)
    val kind = config.getOrNull(NodeKind)
    val role = config.getOrNull(SemanticsProperties.Role)
    val described = config.getOrNull(SemanticsProperties.ContentDescription)?.firstOrNull()
    val text = config.getOrNull(SemanticsProperties.Text)?.joinToString(" ") { it.text }
    val editable = config.getOrNull(SemanticsProperties.EditableText)?.text
    val range = config.getOrNull(SemanticsProperties.ProgressBarRangeInfo)
    val clickable = config.contains(SemanticsActions.OnClick)
    val settable = config.contains(SemanticsActions.SetProgress)
    val focusable = config.contains(SemanticsActions.RequestFocus) || config.contains(SemanticsProperties.Focused)
    val scrolls = config.contains(SemanticsActions.ScrollBy)

    val name = described ?: text ?: editable ?: ""
    val roleName = when {
        kind != null -> kind
        editable != null -> "field"
        range != null -> "slider"
        role == Role.Switch || role == Role.Checkbox -> "switch"
        role == Role.Tab -> "tab"
        role == Role.RadioButton -> "radio"
        role == Role.Button || clickable -> "button"
        text != null -> "text"
        else -> "node"
    }
    val actions = buildList {
        if (clickable) add("click")
        if (focusable) add("focus")
        if (settable || kind == "pin" || kind == "map") add("drag")
        if (scrolls) add("scroll")
    }
    val toggle = config.getOrNull(SemanticsProperties.ToggleableState)
    val state = NodeState(
        selected = config.getOrNull(SemanticsProperties.Selected),
        muted = config.getOrNull(NodeMuted),
        checked = when (toggle) {
            ToggleableState.On -> true
            ToggleableState.Off -> false
            else -> null
        },
        value = range?.current?.toDouble(),
        // A field's text is its value; a name is what it is for ("Name"), so the two are told apart.
        detail = config.getOrNull(SemanticsProperties.StateDescription) ?: if (described != null) editable else null,
    )
    val interesting = tag != null || kind != null || role != null || clickable || settable || editable != null || range != null || text != null
    val bounds = node.boundsInWindow
    val placed = node.layoutInfo.isPlaced && !bounds.isEmpty && bounds.width.isFinite() && bounds.height.isFinite()
    val rect = if (placed) NodeRect(round(bounds.left / scale), round(bounds.top / scale), round(bounds.width / scale), round(bounds.height / scale)) else null
    return Raw(
        parent, tag, kind, roleName, name, interesting,
        config.getOrNull(SemanticsProperties.Focused) == true,
        !config.contains(SemanticsProperties.Disabled),
        state, rect, actions, config.getOrNull(NodeTheme),
    )
}

private fun round(value: Float): Double = Math.round(value * 10.0) / 10.0

/**
 * An id for each of [raws]: its test tag, or else its role and its name as a slug (`button.undo`).
 * An id that is already taken gets a number after it, so every node has an id of its own, and an
 * id made up here never takes one that a tag names.
 */
private fun idsFor(raws: List<Raw>): List<String> {
    val tagged = raws.mapNotNull { it.tag }.toSet()
    val used = mutableSetOf<String>()
    return raws.map { raw ->
        val wanted = raw.tag ?: (raw.role + if (raw.name.isEmpty()) "" else "." + slug(raw.name))
        var candidate = wanted
        var number = 1
        while (candidate in used || (raw.tag == null && candidate in tagged)) candidate = "$wanted.${++number}"
        used += candidate
        candidate
    }
}

/** [name] as lower case words joined by `-`: "Mute Rain on leaves" is `mute-rain-on-leaves`. */
internal fun slug(name: String): String =
    name.lowercase().map { if (it.isLetterOrDigit()) it else '-' }.joinToString("").split('-').filter { it.isNotEmpty() }.joinToString("-").take(48)
