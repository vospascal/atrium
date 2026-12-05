package atrium.app.session

import atrium.engine.ChannelMode
import atrium.engine.HeadTracker
import atrium.engine.ListeningSetup
import atrium.engine.OutputMode
import atrium.engine.PlacedSpeaker
import atrium.engine.Renderer
import atrium.engine.Room
import atrium.engine.RoomPoint
import atrium.engine.SpeakerChannel
import atrium.engine.SpeakerPlacement
import atrium.engine.setupForHeadphones
import atrium.engine.setupForSpeakers

/*
 * The saved listening setups as one piece of text for the settings store, which keeps strings only.
 * It is a codec of our own on purpose: a setup is a handful of numbers and names, and the engine's
 * record is not a file format (a version of the engine that adds a field must not make last week's
 * saved setups unreadable). Plain lines, one block for each setup; a `placement` line opens one
 * layout's speakers, and the `speaker` lines after it belong to it:
 *
 *     atrium listening setups 1
 *     setup Living room
 *     mode SURROUND51
 *     renderer AUTOMATIC
 *     room 5.0 6.0 2.6
 *     seat 0.0 -0.6 1.2
 *     calibration 80.0
 *     tracker AIR_PODS
 *     placement STEREO
 *     speaker LEFT -0.9 0.5 1.2
 *     speaker RIGHT 0.9 0.5 1.2
 *     end
 *
 * Reading is forgiving. Text that is not ours gives null, and the caller starts again from the
 * defaults; a block that does not make sense is left out and the others are kept.
 */

private const val Header = "atrium listening setups 1"

/** [setups] as the text the store keeps; [decodeSetups] reads it back as it was. */
internal fun encodeSetups(setups: List<ListeningSetup>): String = buildString {
    appendLine(Header)
    for (setup in setups) {
        appendLine("setup ${escaped(setup.name)}")
        appendLine("mode ${setup.outputMode.name}")
        appendLine("renderer ${setup.renderer.name}")
        appendLine("room ${setup.room.width} ${setup.room.depth} ${setup.room.height}")
        appendLine("seat ${setup.seat.x} ${setup.seat.y} ${setup.seat.z}")
        setup.calibration?.let { appendLine("calibration $it") }
        setup.headTracker?.let { appendLine("tracker ${it.name}") }
        for (placement in setup.placements) {
            appendLine("placement ${placement.layout.name}")
            for (speaker in placement.speakers) {
                appendLine("speaker ${speaker.channel.name} ${speaker.position.x} ${speaker.position.y} ${speaker.position.z}")
            }
        }
        appendLine("end")
    }
}

/**
 * The setups [text] holds, or null when it is nothing this reads (missing, another format, another
 * version). A name kept twice keeps its first block: a name is how a setup is told from another.
 */
internal fun decodeSetups(text: String?): List<ListeningSetup>? {
    val lines = text?.lines() ?: return null
    if (lines.firstOrNull() != Header) return null
    val setups = mutableListOf<ListeningSetup>()
    var block: SetupBlock? = null
    for (line in lines.drop(1)) {
        val open = block
        when {
            open == null -> if (line.startsWith("setup ")) block = SetupBlock(unescaped(line.removePrefix("setup ")))
            line == "end" -> {
                open.build()?.let { built -> if (setups.none { it.name == built.name }) setups += built }
                block = null
            }
            else -> open.read(line)
        }
    }
    return setups
}

/** The setups a first start offers: headphones, and a pair of speakers on a desk. */
internal fun defaultSetups(): List<ListeningSetup> = listOf(
    setupForHeadphones("Headphones"),
    setupForSpeakers("Desk", OutputMode.STEREO, Room(2.5f, 2f, 2.4f)),
)

/** One setup as it is read, line by line; a line that makes no sense spoils the whole block. */
private class SetupBlock(val name: String) {
    private var mode: OutputMode? = null
    private var renderer: Renderer? = null
    private var room: Room? = null
    private var seat: RoomPoint? = null
    private var calibration: Float? = null
    private var tracker: HeadTracker? = null
    private val placements = mutableListOf<Pair<ChannelMode, MutableList<PlacedSpeaker>>>()
    private var spoiled = false

    fun read(line: String) {
        val words = line.split(' ')
        val read: Any? = when (words[0]) {
            "mode" -> words.getOrNull(1)?.let { word -> OutputMode.entries.firstOrNull { it.name == word } }?.also { mode = it }
            "renderer" -> words.getOrNull(1)?.let { word -> Renderer.entries.firstOrNull { it.name == word } }?.also { renderer = it }
            "room" -> numbers(words, 3)?.let { Room(it[0], it[1], it[2]) }?.also { room = it }
            "seat" -> numbers(words, 3)?.let { RoomPoint(it[0], it[1], it[2]) }?.also { seat = it }
            "calibration" -> numbers(words, 1)?.get(0)?.also { calibration = it }
            "tracker" -> words.getOrNull(1)?.let { word -> HeadTracker.entries.firstOrNull { it.name == word } }?.also { tracker = it }
            "placement" -> words.getOrNull(1)?.takeIf { words.size == 2 }
                ?.let { word -> ChannelMode.entries.firstOrNull { it.name == word } }
                ?.takeIf { layout -> placements.none { it.first == layout } }
                ?.also { placements += it to mutableListOf() }
            "speaker" -> {
                val channel = words.getOrNull(1)?.let { word -> SpeakerChannel.entries.firstOrNull { it.name == word } }
                val at = numbers(words.drop(1), 3)
                val open = placements.lastOrNull()?.second
                if (channel != null && at != null && open != null) {
                    open += PlacedSpeaker(channel, RoomPoint(at[0], at[1], at[2]))
                    channel
                } else {
                    null
                }
            }
            else -> null
        }
        if (read == null) spoiled = true
    }

    fun build(): ListeningSetup? {
        if (spoiled || name.isBlank()) return null
        return ListeningSetup(
            name, mode ?: return null, renderer ?: return null, room ?: return null, seat ?: return null,
            placements.map { (layout, speakers) -> SpeakerPlacement(layout, speakers.toList()) }, calibration, tracker,
        )
    }

    /** The [count] finite numbers after the first word, or null. */
    private fun numbers(words: List<String>, count: Int): List<Float>? {
        if (words.size != count + 1) return null
        val read = words.drop(1).map { it.toFloatOrNull()?.takeIf(Float::isFinite) ?: return null }
        return read
    }
}

private fun escaped(text: String): String =
    text.replace("\\", "\\\\").replace("\n", "\\n").replace("\r", "\\r")

private fun unescaped(text: String): String = buildString {
    var index = 0
    while (index < text.length) {
        val character = text[index++]
        if (character != '\\' || index == text.length) {
            append(character)
            continue
        }
        when (val next = text[index++]) {
            'n' -> append('\n')
            'r' -> append('\r')
            else -> append(next)
        }
    }
}
