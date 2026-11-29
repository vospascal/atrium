package atrium.app.editor

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerKeyboardModifiers
import androidx.compose.ui.input.pointer.isAltPressed
import androidx.compose.ui.input.pointer.isMetaPressed
import androidx.compose.ui.input.pointer.isShiftPressed
import androidx.compose.ui.input.pointer.pointerInput

/**
 * What is selected in the editor: nothing, the listener, one layer of a sound, or one or more
 * sounds by id.
 *
 * A plain click selects one thing. A click with Shift or ⌘ held adds a sound to the others or
 * takes it out again. The listener is only ever selected alone: it is moved and turned by
 * itself, and nothing done to several sounds at once applies to it. A layer is selected alone
 * too, by its [layerId], with or without Shift or ⌘: it is placed, moved and coloured by itself,
 * and what is done to several sounds (moving, duplicating, deleting) does not apply to a layer.
 *
 * [ids] keep the order the sounds were selected in, as Kotlin's sets do (`setOf`, `+`, `-` and
 * `filterTo` keep insertion order): playing several in step lines them up to the first.
 * Equality ignores the order.
 */
internal data class Selection(val ids: Set<String> = emptySet()) {
    /** The one thing selected, or null when nothing or several are. */
    val single: String? get() = ids.singleOrNull()

    operator fun contains(id: String) = id in ids

    /** The one layer selected, or null when none is. */
    val layer: LayerKey? get() = single?.let(::layerKeyOf)

    /** Whether the sound [id] is drawn as selected: it is, or one of its layers is. */
    fun highlights(id: String) = id in ids || layer?.sound == id

    /** After a click on [id], or on empty ground when it is null; [adding] with Shift or ⌘ held. */
    fun clicked(id: String?, adding: Boolean): Selection = when {
        id == null -> if (adding) this else Selection()
        !adding || id.isAlone() || ids.any { it.isAlone() } -> Selection(setOf(id))
        id in ids -> Selection(ids - id)
        else -> Selection(ids + id)
    }

    /** After a click on [id] in a list, where a click on the only selected row lets go of it. */
    fun clickedInList(id: String, adding: Boolean): Selection =
        if (!adding && ids == setOf(id)) Selection() else clicked(id, adding)

    /**
     * After a click on a folder holding the sounds [held] (in subfolders too): just those, or with
     * Shift or ⌘ ([adding]) those added to the others, or taken out again when all are selected.
     */
    fun clickedFolder(held: List<String>, adding: Boolean): Selection = when {
        !adding -> Selection(held.toSet())
        held.isNotEmpty() && ids.containsAll(held) -> Selection(ids - held.toSet())
        else -> Selection(ids.filterTo(mutableSetOf()) { !it.isAlone() } + held)
    }

    /** Whether a folder holding the sounds [held] shows as selected: it holds some, and all are. */
    fun holdsAll(held: List<String>): Boolean = held.isNotEmpty() && ids.containsAll(held)

    /** What a drag that starts on [id] carries: every selected sound when it is one of them, else it alone. */
    fun grabbed(id: String): Selection = if (id in ids && !id.isAlone()) this else Selection(setOf(id))

    /** Without what is no longer in the scene, given the ids of the sounds [present]; a layer goes with its sound. */
    fun among(present: Collection<String>): Selection =
        Selection(ids.filterTo(mutableSetOf()) { it == ListenerId || it in present || layerKeyOf(it)?.sound in present })
}

/** One layer of a sound: the sound's id and the layer's key (`SoundLayer.key`). */
internal data class LayerKey(val sound: String, val key: String)

/**
 * What the selection calls layer [key] of the sound [sound]: the two with "/" between. A sound's
 * id is only `a-z`, `0-9` and `-`, so it never holds a "/" and a layer's id is never a sound's.
 */
internal fun layerId(sound: String, key: String) = "$sound/$key"

/** The layer [id] names, or null when it names a sound or the listener. */
internal fun layerKeyOf(id: String): LayerKey? {
    val split = id.indexOf('/')
    return if (split <= 0 || split == id.lastIndex) null else LayerKey(id.substring(0, split), id.substring(split + 1))
}

/** Whether what [this] names is only ever selected alone: the listener, or a layer. */
private fun String.isAlone() = this == ListenerId || layerKeyOf(this) != null

/**
 * The modifier keys held at the last pointer event over whatever [watch] is put on. A click or
 * a drag reads them as it lands: they come with the pointer event itself, so they are right
 * even when the keys went down while another window had the keyboard.
 */
internal class HeldKeys {
    private var held by mutableStateOf(PointerKeyboardModifiers())

    /** Shift or ⌘: the click adds to the selection. */
    val adding: Boolean get() = held.isShiftPressed || held.isMetaPressed

    /** Alt: the drag leaves copies. */
    val copying: Boolean get() = held.isAltPressed

    val watch: Modifier = Modifier.pointerInput(Unit) {
        awaitPointerEventScope {
            while (true) held = awaitPointerEvent(PointerEventPass.Initial).keyboardModifiers
        }
    }
}

/**
 * What the map and the inspector call the listener when it is selected. Sound ids are lower
 * case, so this one can never be a sound's.
 */
internal const val ListenerId = "Listener"
