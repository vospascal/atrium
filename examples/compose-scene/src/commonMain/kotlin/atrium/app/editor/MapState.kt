package atrium.app.editor

import androidx.compose.ui.graphics.Color
import atrium.app.Point
import atrium.app.ink.parseColor
import atrium.engine.Position
import atrium.engine.SoundLayer
import atrium.engine.SourceDescription

/** A sound as the map draws it: where it is now, relative to the map's origin. */
internal data class Marker(
    val slot: UShort,
    val id: String,
    val name: String,
    val offset: Point,
    /** Metres above the ground. */
    val height: Float,
    val color: Color,
    /** How far it reaches before it has faded to a whisper (m). */
    val reach: Float,
    val ambient: Boolean,
    val beamHalfAngle: Float?,
    val facing: Float,
    /** How wide it sounds, 0 a point to 1 all around. */
    val size: Float,
    /** The arc an ambient sound comes from (degrees): 360 all round. */
    val arc: Float,
    val strength: Float,
    val silent: Boolean,
    /** Whether it is uttering something now; a voice with takes rests between them. */
    val sounding: Boolean,
) {
    /** A sound with a beam can be turned; an ambient or omni one sounds the same whichever way it faces. */
    val turnable: Boolean get() = !ambient && beamHalfAngle != null
}

/**
 * A layer placed apart from its sound, as the map draws it: at its sound's marker plus its
 * offset, joined to that marker ([anchor]) by a thin line.
 */
internal data class LayerMarker(
    val slot: UShort,
    val sound: String,
    val key: String,
    val name: String,
    val offset: Point,
    /** Where its sound's marker is: the other end of the line that joins them. */
    val anchor: Point,
    /** Metres above the ground: its sound's height and its own offset up or down. */
    val height: Float,
    /** Metres above its sound, below when negative. */
    val up: Float,
    val color: Color,
    /** Not heard: its sound is silenced, or the layer is muted or left out by another's solo. */
    val silent: Boolean,
) {
    /** What the selection calls it. */
    val id: String get() = layerId(sound, key)
}

/** A placed layer being dragged: the map owns its [offset] from its sound until the engine reports it there. */
internal data class HeldLayer(val slot: UShort, val key: String, val offset: Position)

/**
 * The placed layers of [sounds] as markers, each where its sound's marker in [markers] is now
 * (live, or held by a drag of the sound, so a layer follows its sound as it moves) plus its
 * offset, or plus [held]'s while that layer is dragged. A layer is in the [foreground] colour
 * unless it or its sound is in [selection], then in its own (or the one [tint] of the Monochrome
 * look). A layer without a place has no marker.
 */
internal fun layerMarkers(
    sounds: List<SourceDescription>,
    markers: List<Marker>,
    held: HeldLayer?,
    selection: Selection,
    foreground: Color,
    tint: Color?,
): List<LayerMarker> = sounds.flatMap { sound ->
    val marker = markers.firstOrNull { it.slot == sound.slot } ?: return@flatMap emptyList()
    val soloed = sound.layers.any { it.solo }
    sound.layers.mapNotNull { layer ->
        val offset = held?.takeIf { it.slot == sound.slot && it.key == layer.key }?.offset ?: layer.offset ?: return@mapNotNull null
        val id = layerId(sound.id, layer.key)
        LayerMarker(
            sound.slot,
            sound.id,
            layer.key,
            layer.name,
            Point(marker.offset.x + offset.x, marker.offset.y + offset.y),
            marker.offset,
            marker.height + offset.z,
            offset.z,
            if (id in selection || sound.id in selection) tint ?: parseColor(layer.color) else foreground,
            silent = marker.silent || !(if (soloed) layer.solo else !layer.mute),
        )
    }
}

/**
 * The offset from its sound that a drag of a placed layer gives, with the pointer at [pointer]
 * and the sound's marker at [sound] (both from the map's origin): the layer goes under the
 * pointer, over the ground, and keeps its [height] above or below its sound.
 */
internal fun layerOffsetFor(pointer: Point, sound: Point, height: Float): Position =
    Position(pointer.x - sound.x, pointer.y - sound.y, height)

/**
 * Where "Place apart" first puts a layer of a sound whose layers are [layers]: a metre east of
 * its sound, or else north, west or south, the first of them that no other placed layer of the
 * sound stands near; east when all four are taken. It is at its sound's height.
 */
internal fun firstPlaceApart(layers: List<SoundLayer>): Position {
    val taken = layers.mapNotNull { it.offset }
    return PlaceApartSides.firstOrNull { side -> taken.none { Point(it.x, it.y).groundDistanceTo(Point(side.x, side.y)) < PlaceApartClear } }
        ?: PlaceApartSides.first()
}

/** The four places "Place apart" tries, a metre from the sound: east, north, west, south. */
private val PlaceApartSides = listOf(Position(1f, 0f, 0f), Position(0f, 1f, 0f), Position(-1f, 0f, 0f), Position(0f, -1f, 0f))

/** A placed layer nearer than this to one of those places takes it (m). */
private const val PlaceApartClear = .5f

/** A sound whose facing handle is being dragged: the map owns its heading until the drag ends. */
internal data class Turned(val slot: UShort, val heading: Float)

/**
 * The sounds being dragged, by slot: the map owns their places until the engine reports the one
 * under the pointer, [lead], where it was dropped. Each keeps its distance to the lead, so several
 * selected sounds move as one. While [copying], with Alt held, the sounds stay where they are
 * and the places are where their copies will land.
 */
internal data class Dragged(val lead: UShort, val start: Map<UShort, Point>, val offsets: Map<UShort, Point>, val copying: Boolean) {
    /** With the lead at [at] and every other sound as far from it as when the drag began. */
    fun movedTo(at: Point): Dragged {
        val from = start.getValue(lead)
        return copy(offsets = start.mapValues { (_, began) -> Point(began.x + at.x - from.x, began.y + at.y - from.y) })
    }
}

/** The listener while it is dragged or turned: the map owns its place and heading until the drag ends. */
internal data class HeldListener(val offset: Point, val heading: Float, val turning: Boolean)

/** How far from its sound the facing handle sits (dp). */
internal const val FacingReach = 46f
