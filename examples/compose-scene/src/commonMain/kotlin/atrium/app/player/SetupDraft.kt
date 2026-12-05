package atrium.app.player

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import atrium.engine.HeadTracker
import atrium.engine.ListeningSetup
import atrium.engine.OutputMode
import atrium.engine.PlacedSpeaker
import atrium.engine.Renderer
import atrium.engine.RoomPoint
import atrium.engine.SpeakerBearing
import atrium.engine.SpeakerChannel
import atrium.engine.setupBearings
import kotlin.math.roundToInt

/** The numbers of the room the editor has fields for. */
internal enum class RoomField(val label: String, val id: String) {
    Width("Width", "width"),
    Depth("Depth", "depth"),
    Height("Height", "height"),
    SeatLeft("Seat from left wall", "seat-left"),
    SeatFront("Seat from front wall", "seat-front"),
    ;

    /** What the field says of [setup], in metres. */
    fun value(setup: ListeningSetup): Float = when (this) {
        Width -> setup.room.width
        Depth -> setup.room.depth
        Height -> setup.room.height
        SeatLeft -> setup.seat.x + setup.room.width / 2
        SeatFront -> setup.room.depth / 2 - setup.seat.y
    }

    /** [setup] with the field set to [metres]; the room moves the seat and the speakers inside it. */
    fun apply(setup: ListeningSetup, metres: Float): ListeningSetup = when (this) {
        Width -> setup.inRoom(setup.room.copy(width = metres))
        Depth -> setup.inRoom(setup.room.copy(depth = metres))
        Height -> setup.inRoom(setup.room.copy(height = metres))
        SeatLeft -> setup.inRoom(setup.room, setup.seat.copy(x = metres - setup.room.width / 2))
        SeatFront -> setup.inRoom(setup.room, setup.seat.copy(y = setup.room.depth / 2 - metres))
    }
}

/**
 * A listening setup as it is being edited: the setup so far, and what is typed in its fields. Nothing here is
 * saved until [OutputSettings.save] keeps it, so Discard and Back leave the saved setup as it was.
 *
 * What the speakers do follows from the output mode: the plan shows the speakers of its layout, and moving
 * one writes that layout's placement alone; the other layouts keep theirs, so switching from 5.1 to stereo
 * finds the stereo pair where it was placed. A number is kept as the text typed while it still says what
 * the setup has ("0,8", "2.50"); a size that reads as a number goes into the room at once, so the drawing
 * follows the typing, and the seat and the speakers are held inside whatever room it makes.
 *
 * [original] is the name the setup was saved under, or null for a new one: it is what Save replaces, so that
 * renaming a setup does not leave the old name behind.
 */
@Stable
internal class SetupDraft(val initial: ListeningSetup, val original: String?) {
    var setup by mutableStateOf(initial)
        private set

    /** The speaker the side panel is about; the layout's first when none was pressed or it has no such speaker. */
    private var pressed by mutableStateOf<SpeakerChannel?>(null)

    private val typed = mutableStateMapOf<String, String>()

    /** Whether there is something to save: anything changed, and a new setup always, since it is not kept yet. */
    val changed: Boolean get() = original == null || edited

    /** Whether anything was changed since the editor opened: the setup, or a field that holds text that is not a number (Save then says so). */
    val edited: Boolean get() = setup != initial || textRefusal() != null

    /** The speakers of the layout and where they stand. */
    val speakers: List<PlacedSpeaker> get() = setup.speakersInRoom()

    /** The speaker the side panel shows. */
    val selected: SpeakerChannel? get() = speakers.firstOrNull { it.channel == pressed }?.channel ?: speakers.firstOrNull()?.channel

    fun select(channel: SpeakerChannel) {
        pressed = channel
    }

    fun rename(name: String) {
        setup = setup.copy(name = name)
    }

    /** Play on [mode]: the layout it names shows its speakers, placed or at the standard's places. */
    fun chooseMode(mode: OutputMode) {
        setup = setup.asMode(mode)
    }

    fun chooseRenderer(renderer: Renderer) {
        setup = setup.copy(renderer = renderer)
    }

    fun chooseTracker(tracker: HeadTracker?) {
        setup = setup.copy(headTracker = tracker)
    }

    /** How loud the output plays full scale (dB SPL), or null for none. */
    fun chooseCalibration(fullScaleDbSpl: Float?) {
        setup = setup.copy(calibration = fullScaleDbSpl)
    }

    /** What a room field shows. */
    fun text(field: RoomField): String = shownNumber(typed[field.id], field.value(setup), ::metres)

    fun type(field: RoomField, text: String) {
        typed[field.id] = text
        metresIn(text)?.let { setup = field.apply(setup, it) }
    }

    /** Drag [channel]'s speaker to [to] on the plan, held inside the room; it stays as high as it was. What was typed is dropped: the plan says where it is now. */
    fun moveSpeaker(channel: SpeakerChannel, to: RoomPoint) {
        typed.clear()
        setup = setup.withSpeakerAt(channel, to)
    }

    /** Drag the seat to [to] on the plan, held inside the room; the ears stay as high as they were. */
    fun moveSeat(to: RoomPoint) {
        typed.clear()
        setup = setup.inRoom(setup.room, to.copy(z = setup.seat.z))
    }

    /** Put the layout's speakers back at the standard's places in this room. */
    fun useDefaultSpeakers() {
        setup = setup.withDefaultSpeakers()
        typed.keys.removeAll { it.startsWith("bearing.") || it.startsWith("distance.") }
    }

    /** Throw the changes away: the setup as it was when the editor opened. */
    fun discard() {
        setup = initial
        typed.clear()
    }

    /** Where the selected speaker is from the seat. */
    fun bearing(): SpeakerBearing? {
        val chosen = speakers.firstOrNull { it.channel == selected } ?: return null
        return setupBearings(setup, listOf(chosen)).firstOrNull()
    }

    /** What the bearing field shows for the selected speaker: whole degrees, clockwise from straight ahead. */
    fun bearingText(): String {
        val channel = selected ?: return ""
        val at = bearing()?.azimuthDegrees ?: return ""
        return shownNumber(typed["bearing.$channel"], at, { it.roundToInt().toString() }, tolerance = 0.5f)
    }

    /** What the distance field shows for the selected speaker: metres from the ears, to a tenth. */
    fun distanceText(): String {
        val channel = selected ?: return ""
        val distance = bearing()?.distance ?: return ""
        return shownNumber(typed["distance.$channel"], distance, { (it * 10).roundToInt().let { tenths -> "${tenths / 10}.${tenths % 10}" } }, tolerance = 0.05f)
    }

    fun typeBearing(text: String) {
        val channel = selected ?: return
        typed["bearing.$channel"] = text
        val azimuth = metresIn(text.removeSuffix("°")) ?: return
        val at = bearing() ?: return
        val speaker = speakers.first { it.channel == channel }
        setup = setup.withSpeakerAt(channel, speakerAt(setup, speaker, azimuth, at.distance))
    }

    fun typeDistance(text: String) {
        val channel = selected ?: return
        typed["distance.$channel"] = text
        val distance = metresIn(text)?.takeIf { it > 0f } ?: return
        val at = bearing() ?: return
        val speaker = speakers.first { it.channel == channel }
        setup = setup.withSpeakerAt(channel, speakerAt(setup, speaker, at.azimuthDegrees, distance))
    }

    /** What is wrong with what is typed, or null: the setup only knows the numbers that read as numbers. */
    fun textRefusal(): String? =
        RoomField.entries
            .firstOrNull { field -> typed[field.id]?.let { metresIn(it) == null } == true }
            ?.let { field -> "${field.label} must be a number of metres." }
            ?: typed.entries.firstOrNull { (key, text) -> (key.startsWith("bearing.") || key.startsWith("distance.")) && metresIn(text.removeSuffix("°")) == null }
                ?.let { (key, _) -> "The ${key.substringBefore('.')} must be a number." }
}
