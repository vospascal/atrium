package atrium.app.editor

import atrium.app.ui.AtriumMeter

/*
 * How a mixer meter maps a level to a height, and which marks it rules, decided apart from the
 * drawing. The conventions are SoundCraft's meter (`widgets.rs`, `meter_pos` and `meter_marks`):
 * a scale that is not even, so the part of the range that matters has the room, and marks that
 * give way instead of crowding. The numbers are Atrium's: the meter reads dB SPL at the listener,
 * from the threshold of hearing to 100 dB. SoundCraft's 0 to -80 dB of digital peaks becomes
 * 100 to 20 dB, with its bottom 10 %, next 20 % and top 70 % kept; the breakpoints are moved to where
 * a nature scene's sounds are (a rustle at 30, a bird at 50 to 70, a thunderclap above 85).
 */

/** How loud a sound reaches the listener, by the zones of the meter; [label] is how the meter says it in words. */
internal enum class MeterZone(val label: String) { Calm("calm"), Loud("loud"), TooLoud("too loud") }

/** Meter scale, zones and marks, in dB SPL at the listener. */
internal object MeterScale {
    /** The bottom of the bar: the threshold of hearing, and what a sound that is not heard reads. */
    const val Floor = 0f

    /** The top of the bar; a louder sound fills it. */
    const val Top = 100f

    /** The bottom tenth of the bar holds [Floor] to here: quieter than a still night in a meadow. */
    const val QuietUpTo = 30f

    /** The next fifth holds from [QuietUpTo] to here: quiet rooms and distant sounds; the top 70 % holds the rest. */
    const val SoftUpTo = 50f

    /** How much of the bar's height each part takes: the first two shares, the third is what is left. */
    private const val QuietShare = .1f
    private const val SoftShare = .2f

    /** The marks the meter rules, loudest first. Those the bar has no room for are left out ([visibleMarks]). */
    val Marks = listOf(100f, AtriumMeter.LoudUpTo, AtriumMeter.CalmUpTo, 60f, 50f, 40f, 30f)

    /** The shortest distance between two marks the meter draws (dp); a mark closer than that to the one above it is dropped. */
    const val MinimumMarkGap = 9f

    /** How far up the bar [db] reaches, 0 to 1: 0 at [Floor] and below (and for NaN), 1 at [Top] and above. */
    fun position(db: Float): Float = when {
        db.isNaN() || db <= Floor -> 0f
        db >= Top -> 1f
        db < QuietUpTo -> (db - Floor) / (QuietUpTo - Floor) * QuietShare
        db < SoftUpTo -> QuietShare + (db - QuietUpTo) / (SoftUpTo - QuietUpTo) * SoftShare
        else -> QuietShare + SoftShare + (db - SoftUpTo) / (Top - SoftUpTo) * (1f - QuietShare - SoftShare)
    }

    /** The zone [db] is in: calm below 70 dB, loud from 70, too loud from 85. */
    fun zoneOf(db: Float): MeterZone = when {
        db >= AtriumMeter.LoudUpTo -> MeterZone.TooLoud
        db >= AtriumMeter.CalmUpTo -> MeterZone.Loud
        else -> MeterZone.Calm
    }
}

/**
 * The marks of [marks] that fit on a bar [height] tall, top down, each with its distance from the
 * top: a mark closer than [gap] to the last one kept is dropped, so a short bar rules fewer. [position]
 * says how far up the bar a mark's value is, 0 to 1.
 */
internal fun visibleMarks(
    marks: List<Float>,
    height: Float,
    gap: Float = MeterScale.MinimumMarkGap,
    position: (Float) -> Float = MeterScale::position,
): List<Pair<Float, Float>> {
    val kept = mutableListOf<Pair<Float, Float>>()
    var last = Float.NEGATIVE_INFINITY
    for (mark in marks) {
        val y = height * (1f - position(mark))
        if (y - last >= gap) {
            kept += mark to y
            last = y
        }
    }
    return kept
}
