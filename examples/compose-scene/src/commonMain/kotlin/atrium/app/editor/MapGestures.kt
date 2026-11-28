package atrium.app.editor

import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import atrium.app.Point
import kotlin.math.pow

/** The sound a pointer at [at] picks in [view] among [markers], if any. */
internal fun pickMarker(markers: List<Marker>, view: TopDown, at: Offset, density: Float): Marker? {
    val (washes, points) = markers.withIndex().partition { it.value.ambient }
    val index = pickAt(
        points.map { it.index to view.toScreen(it.value.offset) },
        washes.map { it.index to view.toScreen(it.value.offset) },
        AmbientRadius * view.pixelsPerMetre,
        at,
        PickRadius * density,
    )
    return index?.let { markers[it] }
}

/**
 * Where [layer] is drawn and picked in [view]: at its place, or, when that is on its sound's dot
 * (a layer straight above or below its sound, which a map from above cannot tell apart), just
 * above the dot for a layer above its sound and just below for one beneath, so the sound and the
 * layer can each be seen and picked.
 */
internal fun layerOnScreen(layer: LayerMarker, view: TopDown, density: Float): Offset {
    val at = view.toScreen(layer.offset)
    val sound = view.toScreen(layer.anchor)
    if ((at - sound).getDistance() >= StackedWithin * density) return at
    return Offset(sound.x, sound.y + (if (layer.up < 0f) StackedLift else -StackedLift) * density)
}

/** The placed layer a pointer at [at] in [view] picks among [layers], if any: they are small, so it has to be nearer. */
internal fun pickLayer(layers: List<LayerMarker>, view: TopDown, at: Offset, density: Float): LayerMarker? =
    nearestWithin(layers.map { layerOnScreen(it, view, density) }, at, LayerPickRadius * density)?.let { layers[it] }

/**
 * What a click at [at] in [view] lands on: the listener at [listenerAt], a placed layer's id
 * ([layerId]), a sound's id, or null for the ground.
 */
internal fun clickedAt(view: TopDown, at: Offset, density: Float, markers: List<Marker>, layers: List<LayerMarker>, listenerAt: Point): String? {
    val onListener = (view.toScreen(listenerAt) - at).getDistance() <= PickRadius * density
    // The listener lies on top: a sound over it, or an ambient one anchored at it, never hides it.
    // A layer is drawn over the sounds, so it is picked before them.
    return if (onListener) ListenerId else (pickLayer(layers, view, at, density)?.id ?: pickMarker(markers, view, at, density)?.id)
}

/** What a drag takes hold of where it starts. */
internal sealed interface Grab {
    /** The facing handle of the selected sound: the drag turns it. */
    data class Facing(val marker: Marker) : Grab

    /** The facing handle of the selected listener: the drag turns the listener. */
    data object ListenerFacing : Grab

    /** The listener: the drag moves it. */
    data object Listener : Grab

    /** A sound: the drag moves it, with every other selected sound. */
    data class Sound(val marker: Marker) : Grab

    /** A placed layer: the drag moves it alone, away from or toward its sound. */
    data class Layer(val marker: LayerMarker) : Grab

    /** Empty ground: the drag moves the view. */
    data object Ground : Grab
}

/**
 * What a drag that starts at [at] in [view] takes hold of among the sounds' [markers] and the
 * placed [layers], with [selection] selected and the listener at [listenerAt] facing [listenerFacing].
 */
internal fun grabAt(
    view: TopDown,
    at: Offset,
    density: Float,
    markers: List<Marker>,
    layers: List<LayerMarker>,
    selection: Selection,
    listenerAt: Point,
    listenerFacing: Float,
): Grab {
    // The facing handle of the selected sound is tried first: it sits away from its dot.
    val focused = markers.firstOrNull { it.id == selection.single && it.turnable }
    val handle = focused?.let { facingHandle(view.toScreen(it.offset), it.facing, FacingReach * density) }
    if (focused != null && handle != null && (handle - at).getDistance() <= HandleRadius * density) {
        return Grab.Facing(focused)
    }
    val listenerOnScreen = view.toScreen(listenerAt)
    if (selection.single == ListenerId &&
        (facingHandle(listenerOnScreen, listenerFacing, FacingReach * density) - at).getDistance() <= HandleRadius * density
    ) {
        return Grab.ListenerFacing
    }
    // The listener before any sound, as it is drawn: on top.
    if ((listenerOnScreen - at).getDistance() <= PickRadius * density) return Grab.Listener
    pickLayer(layers, view, at, density)?.let { return Grab.Layer(it) }
    return pickMarker(markers, view, at, density)?.let { Grab.Sound(it) } ?: Grab.Ground
}

/** The wheel or two fingers zoom about the pointer, as on a map: [onZoom] gets the factor and the point to zoom about. */
internal fun Modifier.zoomOnScroll(key1: Any?, key2: Any?, onZoom: (factor: Float, about: Offset) -> Unit): Modifier =
    pointerInput(key1, key2) {
        awaitPointerEventScope {
            while (true) {
                val event = awaitPointerEvent()
                if (event.type != PointerEventType.Scroll) continue
                val change = event.changes.firstOrNull() ?: continue
                onZoom(ZoomPerNotch.pow(-change.scrollDelta.y), change.position)
                change.consume()
            }
        }
    }

/** How much one notch of a mouse wheel zooms. */
private const val ZoomPerNotch = 1.12f

/** How close to a sound a click or the start of a drag has to be (dp). */
private const val PickRadius = 20f

/** A layer drawn nearer its sound's dot than this is drawn above or below the dot instead (dp). */
private const val StackedWithin = 10f

/** How far above or below its sound's dot such a layer is drawn (dp): clear of the sound's pick and its name. */
private const val StackedLift = 22f

/** How close to a placed layer a click or the start of a drag has to be (dp): less than a sound, so a layer on its sound leaves the sound around it to be picked. */
private const val LayerPickRadius = 12f

/** How close to a facing handle a drag has to start to grab it (dp). */
private const val HandleRadius = 16f

/** How near its anchor an ambient sound can be grabbed (m). */
private const val AmbientRadius = 6f
