package atrium.app.player

import atrium.engine.ChannelMode
import atrium.engine.HeadTracker
import atrium.engine.ListeningSetup
import atrium.engine.NetworkReceiver
import atrium.engine.OutputMode
import atrium.engine.PlacedSpeaker
import atrium.engine.ReceiverLayout
import atrium.engine.ReceiverProtocol
import atrium.engine.RenderMode
import atrium.engine.Renderer
import atrium.engine.Room
import atrium.engine.RoomPoint
import atrium.engine.SpeakerBearing
import atrium.engine.SpeakerChannel
import atrium.engine.SpeakerPlacement
import atrium.engine.automaticRenderer
import atrium.engine.receiverCarries
import atrium.engine.rendererRefusal
import atrium.engine.setupSpeakers
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

/*
 * What the listening-setup screens decide without drawing anything: how a setup reads in a list and under
 * the title, how a speaker is told from the seat, which renderer is greyed and why, whether a receiver
 * must be asked before it is sent less than the setup's layout, and what moving a speaker does to a setup.
 * Kept apart so that each is a plain function a test can call. The rules themselves (which renderer can
 * draw which mode, what a receiver carries) are the engine's (`rendererRefusal`, `receiverCarries`); the
 * app only words them.
 */

/** The speaker layout the output mode places in a room; none for headphones and the scene's own, which have no room. */
internal val OutputMode.layout: ChannelMode?
    get() = when (this) {
        OutputMode.STEREO -> ChannelMode.STEREO
        OutputMode.STEREO21 -> ChannelMode.STEREO21
        OutputMode.QUAD -> ChannelMode.QUAD
        OutputMode.SURROUND51 -> ChannelMode.SURROUND51
        OutputMode.HEADPHONES, OutputMode.SCENES_OWN -> null
    }

/** The output mode's card: its name, and a few words under it. */
internal val OutputMode.title: String
    get() = when (this) {
        OutputMode.HEADPHONES -> "Headphones"
        OutputMode.STEREO -> "Stereo"
        OutputMode.STEREO21 -> "2.1"
        OutputMode.QUAD -> "Quad"
        OutputMode.SURROUND51 -> "5.1"
        OutputMode.SCENES_OWN -> "Scene's own"
    }

internal val OutputMode.caption: String
    get() = when (this) {
        OutputMode.HEADPHONES -> "Binaural"
        OutputMode.STEREO -> "2.0"
        OutputMode.STEREO21 -> "Stereo + sub"
        OutputMode.QUAD -> "4.0"
        OutputMode.SURROUND51 -> "Surround"
        OutputMode.SCENES_OWN -> "Follow scene"
    }

/** The output mode as a short name in a line of words: "5.1", "Headphones". */
private val OutputMode.short: String
    get() = when (this) {
        OutputMode.HEADPHONES -> "Headphones"
        OutputMode.STEREO -> "2.0"
        OutputMode.STEREO21 -> "2.1"
        OutputMode.QUAD -> "4.0"
        OutputMode.SURROUND51 -> "5.1"
        OutputMode.SCENES_OWN -> "Scene's own"
    }

/** The output mode as it reads under the title while it plays: "5.1 surround", "Stereo". */
private val OutputMode.playing: String
    get() = when (this) {
        OutputMode.HEADPHONES -> "Headphones"
        OutputMode.STEREO -> "Stereo"
        OutputMode.STEREO21 -> "2.1 stereo and sub"
        OutputMode.QUAD -> "Quad"
        OutputMode.SURROUND51 -> "5.1 surround"
        OutputMode.SCENES_OWN -> "Scene's own speakers"
    }

internal val Renderer.label: String
    get() = when (this) {
        Renderer.AUTOMATIC -> "Automatic"
        Renderer.BINAURAL -> "Binaural"
        Renderer.DBAP -> "DBAP"
        Renderer.VBAP -> "VBAP"
        Renderer.WORLD_LOCKED -> "World-locked"
        Renderer.AMBISONIC -> "Ambisonic"
    }

internal val RenderMode.label
    get() = when (this) {
        RenderMode.WORLD_LOCKED -> "World-locked"
        RenderMode.VBAP -> "VBAP"
        RenderMode.HRTF -> "Binaural"
        RenderMode.DBAP -> "DBAP"
        RenderMode.AMBISONICS -> "Ambisonics"
    }

internal val ChannelMode.label
    get() = when (this) {
        ChannelMode.STEREO -> "stereo"
        ChannelMode.STEREO21 -> "2.1"
        ChannelMode.QUAD -> "quad"
        ChannelMode.SURROUND51 -> "5.1"
    }

internal val HeadTracker.label
    get() = when (this) {
        HeadTracker.SONY -> "Sony headphones"
        HeadTracker.AIR_PODS -> "AirPods"
        HeadTracker.EXTERNAL -> "OpenTrack"
    }

/** "Room speakers · 5.1 · In use", "Headphones": one line on what a setup is, for a list. */
internal fun setupSummary(setup: ListeningSetup, inUse: Boolean): String = listOfNotNull(
    when (setup.outputMode) {
        OutputMode.HEADPHONES -> "Headphones"
        OutputMode.SCENES_OWN -> "Scene's own speakers"
        else -> "Room speakers · ${setup.outputMode.short}"
    },
    "In use".takeIf { inUse },
).joinToString(" · ")

/**
 * What plays, under the scene's title: the setup's layout and its renderer, "5.1 surround · Automatic". On a
 * receiver that cannot carry the layout the setup is cast as its front pair, as the engine does it: "Stereo
 * (cast) · DBAP", by the setup's renderer if that can draw a pair, else by what Automatic stands for there.
 */
internal fun playingLine(setup: ListeningSetup, narrowed: Boolean): String {
    if (!narrowed) return "${setup.outputMode.playing} · ${setup.renderer.label}"
    val pair = automaticRenderer(OutputMode.STEREO)
    val drawn = if (setup.renderer == Renderer.AUTOMATIC || rendererRefusal(OutputMode.STEREO, setup.renderer) != null) {
        pair?.label
    } else {
        setup.renderer.label
    }
    return "Stereo (cast) · ${drawn ?: setup.renderer.label}"
}

/**
 * What to write under the renderer chips so a greyed one says why without a pointer on it: each reason
 * once, with the renderers it holds against, "Binaural, Ambisonic: binaural is for headphones".
 */
internal fun rendererNotes(mode: OutputMode): List<String> =
    Renderer.entries
        .mapNotNull { renderer -> rendererRefusal(mode, renderer)?.let { reason -> renderer to reason } }
        .groupBy({ it.second }, { it.first })
        .map { (reason, renderers) -> renderers.joinToString(", ") { it.label } + ": " + reason }

/** [setup] as [mode]: the renderer stays unless it cannot draw the new mode, then it is Automatic; the room, the seat and every layout's speakers stay. */
internal fun ListeningSetup.asMode(mode: OutputMode): ListeningSetup =
    copy(outputMode = mode, renderer = if (rendererRefusal(mode, renderer) == null) renderer else Renderer.AUTOMATIC)

/** The speakers the setup's layout has and where they stand, as placed or by default; none for headphones and the scene's own. */
internal fun ListeningSetup.speakersInRoom(): List<PlacedSpeaker> =
    outputMode.layout?.let { setupSpeakers(this, it) }.orEmpty()

/** The setup with [channel]'s speaker of the current layout at [to], held inside the room; the others of the layout, and the other layouts, stay. */
internal fun ListeningSetup.withSpeakerAt(channel: SpeakerChannel, to: RoomPoint): ListeningSetup {
    val layout = outputMode.layout ?: return this
    val moved = speakersInRoom().map { speaker ->
        if (speaker.channel != channel) speaker else speaker.copy(position = clampedInto(room, to.copy(z = speaker.position.z)))
    }
    return copy(placements = placements.filter { it.layout != layout } + SpeakerPlacement(layout, moved))
}

/** The setup with the current layout's speakers at the standard's places again: its placement is dropped, so the default stands. */
internal fun ListeningSetup.withDefaultSpeakers(): ListeningSetup {
    val layout = outputMode.layout ?: return this
    return copy(placements = placements.filter { it.layout != layout })
}

/** Whether the current layout's speakers have been placed by hand. */
internal fun ListeningSetup.placedByHand(): Boolean = outputMode.layout?.let { layout -> placements.any { it.layout == layout } } ?: false

/** The room [size] and the seat held inside it, and every placed speaker: a smaller room moves them to its walls instead of leaving them outside. */
internal fun ListeningSetup.inRoom(size: Room, seat: RoomPoint = this.seat): ListeningSetup {
    val held = listOf(size.width, size.depth, size.height).all { it in RoomSizes }
    // Only a room the engine accepts moves things: a size on its way to one (a 0 on the way to 0.8) must not pull them in.
    if (!held) return copy(room = size, seat = seat)
    return copy(
        room = size,
        seat = clampedInto(size, seat),
        placements = placements.map { placement ->
            placement.copy(speakers = placement.speakers.map { it.copy(position = clampedInto(size, it.position)) })
        },
    )
}

/**
 * Where [speaker] stands when it is [azimuth] degrees from straight ahead (clockwise positive) and [distance] metres
 * from the ears, at the height it has: the way a listener says it, as the engine's bearing reads it. The distance is
 * the straight line, so a speaker above the ears stands a little nearer in the plan than its distance; one too near
 * its height to reach the distance stands on the seat.
 */
internal fun speakerAt(setup: ListeningSetup, speaker: PlacedSpeaker, azimuth: Float, distance: Float): RoomPoint {
    val rise = speaker.position.z - setup.seat.z
    val across = sqrt((distance * distance - rise * rise).coerceAtLeast(0f))
    val turn = azimuth * (kotlin.math.PI.toFloat() / 180f)
    return RoomPoint(setup.seat.x + across * sin(turn), setup.seat.y + across * cos(turn), speaker.position.z)
}

/** Whether sending [setup] to [receiver] needs a question first: an AirPlay music input takes two channels, so a larger layout would be cast as its front pair. */
internal fun needsStereoAsk(receiver: NetworkReceiver, setup: ListeningSetup): Boolean =
    receiver.protocol == ReceiverProtocol.AIR_PLAY && !receiverCarries(receiver, setup.outputMode)

/** The question before casting in stereo. */
internal fun stereoAsk(receiverName: String, setupName: String): String = "$receiverName plays stereo only. Cast $setupName in stereo?"

/** "AirPlay · stereo only", "AirPlay · up to 5.1": what a receiver is, in a few words under its name. */
internal fun receiverCaption(receiver: NetworkReceiver): String {
    val protocol = when (receiver.protocol) {
        ReceiverProtocol.AIR_PLAY -> "AirPlay"
        ReceiverProtocol.CAST -> "Google Cast"
    }
    val layouts = receiver.layouts
    val carries = when {
        receiver.protocol == ReceiverProtocol.CAST -> "not built yet"
        layouts == listOf(ReceiverLayout.STEREO) -> "stereo only"
        layouts.isEmpty() -> "no layout"
        else -> "up to ${layouts.first().label}"
    }
    val pairing = if (receiver.pairsWithPin && !receiver.paired) " · not paired" else ""
    return "$protocol · $carries$pairing"
}

/** The room a new setup of room speakers starts in: a living room. */
internal val NewRoom = Room(5f, 6f, 2.6f)

/** [base], or the first of "[base] 2", "[base] 3" that no name in [taken] has. */
internal fun uniqueName(base: String, taken: Collection<String>): String =
    generateSequence(1) { it + 1 }.map { if (it == 1) base else "$base $it" }.first { it !in taken }

internal val SpeakerChannel.shortLabel: String
    get() = when (this) {
        SpeakerChannel.LEFT -> "L"
        SpeakerChannel.RIGHT -> "R"
        SpeakerChannel.CENTRE -> "C"
        SpeakerChannel.SUBWOOFER -> "Sub"
        SpeakerChannel.LEFT_SURROUND -> "Ls"
        SpeakerChannel.RIGHT_SURROUND -> "Rs"
    }

internal val SpeakerChannel.label: String
    get() = when (this) {
        SpeakerChannel.LEFT -> "Left"
        SpeakerChannel.RIGHT -> "Right"
        SpeakerChannel.CENTRE -> "Centre"
        SpeakerChannel.SUBWOOFER -> "Subwoofer"
        SpeakerChannel.LEFT_SURROUND -> "Left surround"
        SpeakerChannel.RIGHT_SURROUND -> "Right surround"
    }

/** A speaker's id in the window: `setup.editor.speaker.left_surround`. */
internal fun speakerNodeId(channel: SpeakerChannel): String = "setup.editor.speaker." + channel.name.lowercase()

/** Where a speaker is from the seat, as a listener checks it against a standard: "C · 9° right · 2.5 m". */
internal fun bearingText(bearing: SpeakerBearing): String {
    val azimuth = bearing.azimuthDegrees.roundToInt()
    val elevation = bearing.elevationDegrees.roundToInt()
    val direction = when {
        azimuth == 0 -> "ahead"
        abs(azimuth) == 180 -> "behind"
        azimuth > 0 -> "$azimuth° right"
        else -> "${-azimuth}° left"
    }
    val tenths = (bearing.distance * 10).roundToInt()
    return listOfNotNull(
        bearing.channel.shortLabel,
        direction,
        when {
            elevation > 0 -> "$elevation° up"
            elevation < 0 -> "${-elevation}° down"
            else -> null
        },
        "${tenths / 10}.${tenths % 10} m",
    ).joinToString(" · ")
}

/** [point] moved onto the nearest place inside [room], its height kept between the floor and the ceiling. */
internal fun clampedInto(room: Room, point: RoomPoint): RoomPoint = RoomPoint(
    point.x.coerceIn(-room.width / 2, room.width / 2),
    point.y.coerceIn(-room.depth / 2, room.depth / 2),
    point.z.coerceIn(0f, room.height),
)

/** The room sizes the engine accepts (m). */
internal val RoomSizes = 0.5f..100f

/** [size] as a field shows it: "2.5", and "3" for a whole number of metres. */
/** [size] in metres to the centimetre, with no trailing zeros: a dragged seat shows "1.77", not "1.773569". */
internal fun metres(size: Float): String {
    val centimetres = (size * 100).roundToInt()
    val whole = abs(centimetres) / 100
    val fraction = (abs(centimetres) % 100).toString().padStart(2, '0').trimEnd('0')
    val sign = if (centimetres < 0) "-" else ""
    return if (fraction.isEmpty()) "$sign$whole" else "$sign$whole.$fraction"
}

/** The metres [text] says, or null while it is not a number yet. A comma is the decimal mark where people write one. */
internal fun metresIn(text: String): Float? = text.trim().replace(',', '.').toFloatOrNull()?.takeIf { it.isFinite() }

/**
 * What a field shows: the [typed] text while it still says [value] (so "0,8" and "2.50" stay as written while
 * they are typed) or is not a number yet (an emptied field, a lone "-": the setup is unchanged by it, and Save
 * refuses it), else [value] itself, which has moved since: a speaker was dragged, or the room clamped it.
 */
internal fun shownNumber(typed: String?, value: Float, format: (Float) -> String, tolerance: Float = 0.001f): String =
    typed?.takeIf { text -> metresIn(text)?.let { abs(it - value) <= tolerance } ?: true } ?: format(value)

/**
 * Why a speaker of [draft] cannot be played alone now, or null when it can. Only the setup in use, while a scene
 * plays, has its speakers to play it from, and the engine plays what it was given: what is drawn and not saved
 * cannot be heard. [playing] is the setup the engine plays, none with nothing playing; [original] the name [draft]
 * was saved under.
 */
internal fun speakerTestReason(playing: ListeningSetup?, original: String?, draft: ListeningSetup): String? = when {
    playing == null -> "Choose this setup and play a scene to hear each speaker."
    original == null || playing.name != original -> "Choose this setup on Now playing to hear each speaker."
    playing != draft -> "Save to hear the speakers where you put them."
    else -> null
}
