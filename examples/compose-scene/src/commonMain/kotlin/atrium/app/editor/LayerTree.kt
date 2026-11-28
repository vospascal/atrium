package atrium.app.editor

/*
 * The Layers panel as a tree of folders, decided apart from the drawing.
 *
 * A folder is a sound's `group` read as a path: "Weather/Rain" is the folder Rain inside the
 * folder Weather. A folder has no place and nothing of its own in the scene file or the engine;
 * it is only the sounds whose group starts with its path. Moving or renaming one rewrites the
 * group of every sound under it. A folder made with New folder lives only in the app until a
 * sound is put in it, since the scene file has nowhere to keep an empty one.
 */

/**
 * The folders a sound's [group] puts it in, outermost first: the text between the slashes,
 * trimmed, with empty pieces dropped, so "Weather//Rain " reads Weather, Rain. No group is no
 * folder: the sound is under [UngroupedLayers].
 */
internal fun folderPath(group: String?): List<String> =
    group?.split('/')?.map { it.trim() }?.filter { it.isNotEmpty() }.orEmpty()

/** The group text that puts a sound in the folder at [path]; null, no group, for none. */
internal fun groupFor(path: List<String>): String? = path.joinToString("/").ifEmpty { null }

/** Whether [path] is [folder] itself or lies somewhere inside it. */
internal fun List<String>.isAtOrInside(folder: List<String>): Boolean =
    size >= folder.size && subList(0, folder.size) == folder

/** One line of the tree: a folder, or a sound. */
internal sealed interface LayerNode<out T>

/** A sound in a folder. */
internal data class LayerSound<out T>(val sound: T) : LayerNode<T>

/**
 * A folder at [path], holding [children] (sounds and folders) in the order their first sound
 * stands in the scene; folders made in the app and still empty come last. [other] is the heading
 * for sounds in no folder: its path is empty, and it cannot be moved or renamed. The root of the
 * tree has an empty path too and is never drawn.
 */
internal data class LayerFolder<out T>(
    val path: List<String>,
    val children: List<LayerNode<T>>,
    val other: Boolean = false,
) : LayerNode<T> {
    /** What its heading says. */
    val name: String get() = if (other) UngroupedLayers else path.lastOrNull().orEmpty()

    /** What its folded state is kept under: its path as group text, or "" for [other]. */
    val key: String get() = if (other) "" else path.joinToString("/")

    /** Every sound under it, in subfolders too, in the order the tree shows them. */
    val sounds: List<T>
        get() = children.flatMap { child ->
            when (child) {
                is LayerSound -> listOf(child.sound)
                is LayerFolder -> child.sounds
            }
        }

    /** The folder at [path] in this tree, or null when there is none. */
    fun folderAt(path: List<String>): LayerFolder<T>? {
        if (path == this.path && !other) return this
        return children.firstNotNullOfOrNull { child ->
            (child as? LayerFolder)?.takeIf { !it.other && path.isAtOrInside(it.path) }?.folderAt(path)
        }
    }
}

/**
 * The scene's [sounds] as a tree, in scene order: a folder stands where the first sound under it,
 * at any depth, stands in the scene, and [UngroupedLayers] where the first sound in no folder
 * does. [made] are folders made in the app; one that holds no sound yet is added, empty, at the
 * end of its parent.
 */
internal fun <T> layerTree(sounds: List<T>, groupOf: (T) -> String?, made: Collection<List<String>> = emptyList()): LayerFolder<T> {
    val root = Building<T>(emptyList())
    for (sound in sounds) {
        val path = folderPath(groupOf(sound))
        val folder = if (path.isEmpty()) root.otherFolder() else root.folderAlong(path)
        folder.children += Building.Sound(sound)
    }
    for (path in made) if (path.isNotEmpty()) root.folderAlong(path)
    return root.built()
}

/** A tree while it is put together: children are added as they are first met. */
private class Building<T>(val path: List<String>, val other: Boolean = false) {
    sealed interface Child<T>
    class Sound<T>(val sound: T) : Child<T>
    class Folder<T>(val folder: Building<T>) : Child<T>

    val children = mutableListOf<Child<T>>()

    fun otherFolder(): Building<T> = subfolder { it.other } ?: Building<T>(emptyList(), other = true).also { children += Folder(it) }

    /** The folder at [rest] under this one, made on the way where it is missing. */
    fun folderAlong(rest: List<String>): Building<T> {
        if (rest.isEmpty()) return this
        val name = rest.first()
        val next = subfolder { !it.other && it.path.last() == name } ?: Building<T>(path + name).also { children += Folder(it) }
        return next.folderAlong(rest.drop(1))
    }

    private fun subfolder(matching: (Building<T>) -> Boolean): Building<T>? =
        children.firstNotNullOfOrNull { (it as? Folder<T>)?.folder?.takeIf(matching) }

    fun built(): LayerFolder<T> = LayerFolder(
        path,
        children.map { child ->
            when (child) {
                is Sound -> LayerSound(child.sound)
                is Folder -> child.folder.built()
            }
        },
        other,
    )
}

/** A line of the Layers panel as it is drawn, [depth] steps in from the left. */
internal sealed interface LayerLine<out T> {
    val depth: Int

    /** The folder a sound let go over this line goes into. */
    val dropInto: LayerFolder<T>
}

/** A folder's heading; [folded] hides what it holds, and the heading then says how many sounds that is. */
internal data class FolderLine<T>(val folder: LayerFolder<T>, override val depth: Int, val folded: Boolean) : LayerLine<T> {
    override val dropInto: LayerFolder<T> get() = folder
}

/** A sound in [folder]; [open] when its layers show under it, null when it has none. */
internal data class SoundLine<T>(val sound: T, val folder: LayerFolder<T>, override val depth: Int, val open: Boolean?) : LayerLine<T> {
    override val dropInto: LayerFolder<T> get() = folder
}

/** Layer [index] of a sound in [folder], shown under the sound. */
internal data class SoundLayerLine<T>(val sound: T, val index: Int, val folder: LayerFolder<T>, override val depth: Int) : LayerLine<T> {
    override val dropInto: LayerFolder<T> get() = folder
}

/** The note in a folder that holds nothing yet: the scene file keeps only folders with sounds. */
internal data class EmptyFolderLine<T>(val folder: LayerFolder<T>, override val depth: Int) : LayerLine<T> {
    override val dropInto: LayerFolder<T> get() = folder
}

/**
 * The lines the panel draws for [tree]: each folder's heading, then, unless its key is in
 * [folded], what it holds one step further in. A sound whose id is in [openSounds] has its
 * layers under it, one step further in again; [layerCount] says how many a sound has.
 */
internal fun <T> layerLines(
    tree: LayerFolder<T>,
    folded: Set<String>,
    openSounds: Set<String>,
    idOf: (T) -> String,
    layerCount: (T) -> Int,
): List<LayerLine<T>> {
    val lines = mutableListOf<LayerLine<T>>()
    fun add(folder: LayerFolder<T>, depth: Int) {
        for (child in folder.children) {
            when (child) {
                is LayerFolder -> {
                    val shut = child.key in folded
                    lines += FolderLine(child, depth, shut)
                    if (shut) continue
                    if (child.children.isEmpty()) lines += EmptyFolderLine(child, depth + 1)
                    add(child, depth + 1)
                }
                is LayerSound -> {
                    val layers = layerCount(child.sound)
                    val open = if (layers == 0) null else idOf(child.sound) in openSounds
                    lines += SoundLine(child.sound, folder, depth, open)
                    if (open == true) repeat(layers) { lines += SoundLayerLine(child.sound, it, folder, depth + 1) }
                }
            }
        }
    }
    add(tree, 0)
    return lines
}

/**
 * Moving a folder from [from] to [to]: every path at or under [from] is put under [to] instead,
 * keeping what lies below. Renaming a folder is a move to its new name beside it.
 */
internal data class FolderMove(val from: List<String>, val to: List<String>) {
    /** Where [path] goes, or null when it is not at or under [from]. */
    fun applyTo(path: List<String>): List<String>? =
        if (from.isNotEmpty() && path.isAtOrInside(from)) to + path.drop(from.size) else null
}

/** The new group of every one of [sounds] that [move] changes; the rest are left out. */
internal fun <T> regrouped(sounds: List<T>, groupOf: (T) -> String?, move: FolderMove): List<Pair<T, String?>> =
    sounds.mapNotNull { sound ->
        val path = folderPath(groupOf(sound))
        val moved = move.applyTo(path)
        if (moved == null || moved == path) null else sound to groupFor(moved)
    }

/** The folders made in the app after [move]: those it touches go with it, and none ends up twice or at the top. */
internal fun movedFolders(made: List<List<String>>, move: FolderMove): List<List<String>> =
    made.map { move.applyTo(it) ?: it }.filter { it.isNotEmpty() }.distinct()

/** The new group of every one of [sounds] let go over the folder at [into] (empty for no folder) that is not in it already. */
internal fun <T> droppedInto(sounds: List<T>, groupOf: (T) -> String?, into: List<String>): List<Pair<T, String?>> =
    sounds.filter { folderPath(groupOf(it)) != into }.map { it to groupFor(into) }

/**
 * The folder at [folder] let go over the folder at [into] (empty for the top level): it moves
 * inside, keeping its name. Null when nothing would change, as when it is let go over the folder
 * it is already in, and when [into] is the folder itself or lies inside it, where it cannot go.
 */
internal fun folderDropped(folder: List<String>, into: List<String>): FolderMove? {
    if (folder.isEmpty() || into.isAtOrInside(folder)) return null
    return FolderMove(folder, into + folder.last()).takeIf { it.to != it.from }
}

/**
 * Why a folder at [folder] cannot be called [name], or null when it can. A name is one folder's,
 * so it cannot hold a slash; and "Other" at the top is where the sounds in no folder are.
 */
internal fun folderNameRefusal(folder: List<String>, name: String): String? = when {
    '/' in name -> "A folder's name cannot hold “/”."
    folder.size == 1 && name.trim() == UngroupedLayers -> "“$UngroupedLayers” is for the sounds in no folder."
    else -> null
}

/**
 * Renaming the folder at [folder] to [name]. Its sounds and subfolders stay in it, under the new
 * name; a name a folder beside it already has puts them in that folder. An empty name lets go of
 * the folder: what it holds goes up into the folder around it, or into no folder at the top.
 * Null when the name is the one it has, or is refused by [folderNameRefusal].
 */
internal fun folderRenamed(folder: List<String>, name: String): FolderMove? {
    if (folder.isEmpty() || folderNameRefusal(folder, name) != null) return null
    val parent = folder.dropLast(1)
    val trimmed = name.trim()
    return FolderMove(folder, if (trimmed.isEmpty()) parent else parent + trimmed).takeIf { it.to != it.from }
}

/** A new folder inside the folder at [inside] of [tree]: "New folder", numbered past any beside it of that name. */
internal fun <T> newFolderPath(tree: LayerFolder<T>, inside: List<String>): List<String> {
    val beside = (tree.folderAt(inside) ?: tree).children.filterIsInstance<LayerFolder<T>>().filterNot { it.other }.map { it.name }.toSet()
    val name = generateSequence(1) { it + 1 }.map { if (it == 1) NewFolderName else "$NewFolderName $it" }.first { it !in beside }
    return inside + name
}

/**
 * Which folder of [tree] New folder goes in: the one last [clicked], while what is selected is
 * still just its sounds (nothing, for an empty one); otherwise the top level.
 */
internal fun <T> newFolderParent(tree: LayerFolder<T>, clicked: List<String>?, selection: Selection, idOf: (T) -> String): List<String> {
    val folder = clicked?.let(tree::folderAt) ?: return emptyList()
    return if (folder.sounds.map(idOf).toSet() == selection.ids) folder.path else emptyList()
}

/** What a folder made with New folder is called until it is renamed. */
internal const val NewFolderName = "New folder"

/** What is dragged in the Layers panel: sounds by their rows, or a folder by its heading. */
internal sealed interface LayerDrag {
    /** The sounds [ids], called [name] while they are carried. */
    data class Sounds(val ids: List<String>, val name: String) : LayerDrag

    /** The folder at [path]. */
    data class Folder(val path: List<String>) : LayerDrag
}

/**
 * What a drag says beside the pointer: where [dragged] would go if let go over a line of the
 * folder at [over], or only what it is when it is over nothing that takes it, or over the place
 * it already is. [over] with an empty path ([UngroupedLayers], or the strip under the tree) is no
 * folder for sounds and the top level for a folder.
 */
internal fun dropLabel(dragged: LayerDrag, over: LayerFolder<*>?): String {
    val name = when (dragged) {
        is LayerDrag.Sounds -> dragged.name
        is LayerDrag.Folder -> dragged.path.last()
    }
    if (over == null) return name
    return when (dragged) {
        is LayerDrag.Sounds -> if (over.path.isEmpty()) "Out of every folder" else "Into ${over.name}"
        is LayerDrag.Folder -> when {
            over.path.isAtOrInside(dragged.path) -> "Not into itself"
            folderDropped(dragged.path, over.path) == null -> name
            over.path.isEmpty() -> "To the top level"
            else -> "Into ${over.name}"
        }
    }
}
