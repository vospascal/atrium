package atrium.app.control

import atrium.engine.UiException

/**
 * The node a request means by [target]: the one whose id it is, else the one whose name it is exactly.
 * A name two nodes have (the map's pin and the layers' row of one sound are both "Rain") needs the
 * [role] too, or the id. A target that is missing, ambiguous or disabled fails with a reason that
 * says which nodes there are, so the next request can be right.
 */
internal fun resolveTarget(nodes: List<InspectedNode>, target: String, role: String?): InspectedNode {
    val pool = if (role == null) nodes else nodes.filter { it.role == role }
    val byId = pool.firstOrNull { it.id == target }
    val named = pool.filter { it.name == target }
    val found = when {
        byId != null -> byId
        named.size == 1 -> named.single()
        named.size > 1 -> throw UiException.Failed(
            "`$target` names ${named.size} nodes: ${named.joinToString(", ") { "`${it.id}` (${it.role})" }}; use one of the ids, or add a role",
        )
        else -> {
            val similar = pool.filter { it.name.contains(target, ignoreCase = true) || it.id.contains(target, ignoreCase = true) }.take(8)
            val hint = if (similar.isEmpty()) "ui.inspect lists what there is" else "did you mean ${similar.joinToString(", ") { "`${it.id}` (\"${it.name}\")" }}?"
            throw UiException.Failed("nothing in the window has the id or name `$target`${if (role == null) "" else " as a $role"}; $hint")
        }
    }
    if (!found.enabled) throw UiException.Failed("`${found.id}` (\"${found.name}\") is disabled")
    return found
}

/** The innermost listed node that has the point ([x], [y]) in it, or null when none does. */
internal fun nodeAt(nodes: List<InspectedNode>, x: Double, y: Double): InspectedNode? =
    nodes.filter { it.rect.contains(x, y) && it.role != "text" }.minByOrNull { it.rect.area }

/** A point in the window, in dp, and the id of the node it is the centre of or lies in, when there is one. */
internal data class Spot(val x: Double, val y: Double, val node: String?)

/**
 * Where [spec] means: a node (its id or exact name, as a string) at its centre, or an object with `x` and
 * `y` in dp from the window's top left. [role] narrows a name.
 */
internal fun spotOf(spec: Any?, role: String?, nodes: () -> List<InspectedNode>, what: String): Spot {
    when (spec) {
        is String -> {
            val found = resolveTarget(nodes(), spec, role)
            return Spot(found.rect.centreX, found.rect.centreY, found.id)
        }
        is Map<*, *> -> {
            val x = (spec["x"] as? Number)?.toDouble()
            val y = (spec["y"] as? Number)?.toDouble()
            if (x == null || y == null) throw UiException.Failed("$what needs both x and y")
            return Spot(x, y, nodeAt(nodes(), x, y)?.id)
        }
        else -> throw UiException.Failed("$what must be a node's id or name, or an object with x and y")
    }
}
