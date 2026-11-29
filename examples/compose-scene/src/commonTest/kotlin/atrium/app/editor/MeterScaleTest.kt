package atrium.app.editor

import atrium.app.ui.AtriumMeter
import kotlin.math.PI
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** What a mixer meter shows for a level: where it lies on the bar, which zone it is in, which marks fit. */
class MeterScaleTest {
    private fun near(expected: Float, actual: Float, tolerance: Float = 1e-5f) =
        assertTrue(abs(expected - actual) <= tolerance, "expected $expected, got $actual")

    /** SoundCraft's shares kept: the bottom 10 % for the quietest part, the next 20 %, and 70 % for the rest. */
    @Test
    fun theScaleGivesTheBottomTenAndTheNextTwentyAndTheTopSeventyPercent() {
        near(0f, MeterScale.position(MeterScale.Floor))
        near(.1f, MeterScale.position(MeterScale.QuietUpTo))
        near(.3f, MeterScale.position(MeterScale.SoftUpTo))
        near(1f, MeterScale.position(MeterScale.Top))
        near(.05f, MeterScale.position(MeterScale.QuietUpTo / 2))
        near(.2f, MeterScale.position((MeterScale.QuietUpTo + MeterScale.SoftUpTo) / 2))
        near(.65f, MeterScale.position((MeterScale.SoftUpTo + MeterScale.Top) / 2))
    }

    /** A louder sound never reads lower on the bar, and nothing leaves it. */
    @Test
    fun theScaleRisesWithTheLevelAndStopsAtTheEnds() {
        var last = -1f
        for (tenths in -100..1300) {
            val position = MeterScale.position(tenths / 10f)
            assertTrue(position >= last, "$tenths tenths of a dB reads lower than the one before")
            assertTrue(position in 0f..1f)
            last = position
        }
        assertEquals(0f, MeterScale.position(-30f))
        assertEquals(1f, MeterScale.position(140f))
        assertEquals(0f, MeterScale.position(Float.NaN))
    }

    @Test
    fun theZonesChangeAtSeventyAndEightyFive() {
        assertEquals(MeterZone.Calm, MeterScale.zoneOf(0f))
        assertEquals(MeterZone.Calm, MeterScale.zoneOf(69.9f))
        assertEquals(MeterZone.Loud, MeterScale.zoneOf(AtriumMeter.CalmUpTo))
        assertEquals(MeterZone.Loud, MeterScale.zoneOf(84.9f))
        assertEquals(MeterZone.TooLoud, MeterScale.zoneOf(AtriumMeter.LoudUpTo))
        assertEquals(MeterZone.TooLoud, MeterScale.zoneOf(120f))
    }

    /** The marks include the two zone edges, so a colour change always has its number. */
    @Test
    fun theMarksNameTheZoneEdges() {
        assertTrue(AtriumMeter.CalmUpTo in MeterScale.Marks && AtriumMeter.LoudUpTo in MeterScale.Marks)
        assertEquals(MeterScale.Marks.sortedDescending(), MeterScale.Marks, "loudest first, as they are drawn from the top")
    }

    /** No two marks drawn are closer than 9 pt, whatever the height; a taller bar keeps more, and the top mark is always kept. */
    @Test
    fun marksCloserThanNinePointsAreDropped() {
        var most = 0
        for (height in listOf(40f, 60f, 80f, 100f, 120f, 160f, 240f)) {
            val kept = visibleMarks(MeterScale.Marks, height)
            kept.zipWithNext().forEach { (above, below) -> assertTrue(below.second - above.second >= 9f, "at $height: $above then $below") }
            assertEquals(MeterScale.Marks.first(), kept.first().first, "the top mark is kept at $height")
            assertTrue(kept.size >= most, "a taller bar keeps no fewer marks")
            most = kept.size
        }
        assertEquals(MeterScale.Marks.size, visibleMarks(MeterScale.Marks, 240f).size, "every mark fits on a tall bar")
        assertTrue(visibleMarks(MeterScale.Marks, 40f).size < MeterScale.Marks.size, "a short bar drops some")
    }

    @Test
    fun aMarkIsDrawnWhereTheScalePutsIt() {
        val height = 200f
        val kept = visibleMarks(MeterScale.Marks, height).toMap()
        near(0f, kept.getValue(100f))
        near(height * (1f - MeterScale.position(AtriumMeter.CalmUpTo)), kept.getValue(AtriumMeter.CalmUpTo))
    }

    @Test
    fun theMeterSaysInWordsHowLoudASoundReachesYou() {
        assertEquals("Frogs reaches you at 52 dB SPL", reachSentence("Frogs", 52.2f))
        assertEquals("Frogs reaches you at 70 dB SPL, loud", reachSentence("Frogs", 70f))
        assertEquals("Thunder reaches you at 91 dB SPL, too loud", reachSentence("Thunder", 91f))
        assertEquals("Frogs is not heard now", reachSentence("Frogs", MeterScale.Floor))
    }

    /** Straight ahead is up, to the listener's right is right, behind is down: whichever way the listener faces. */
    @Test
    fun theMiniMapPutsWhatIsAheadAtTheTop() {
        val north = (PI / 2).toFloat()
        // Facing north: a sound due north is up, due east is right, due south is down, due west is left.
        val ahead = miniMapDot(0f, 10f, north)
        near(0f, ahead.x); assertTrue(ahead.y < 0f)
        val right = miniMapDot(10f, 0f, north)
        assertTrue(right.x > 0f); near(0f, right.y)
        val behind = miniMapDot(0f, -10f, north)
        near(0f, behind.x); assertTrue(behind.y > 0f)
        val left = miniMapDot(-10f, 0f, north)
        assertTrue(left.x < 0f); near(0f, left.y)
        // The listener turns to face east: the sound that was east is now ahead, and the one that was north is on the left.
        val turned = 0f
        val nowAhead = miniMapDot(10f, 0f, turned)
        near(0f, nowAhead.x); assertTrue(nowAhead.y < 0f)
        val nowLeft = miniMapDot(0f, 10f, turned)
        assertTrue(nowLeft.x < 0f)
    }

    /** Distance is compressed: each doubling moves the dot by the same step, and the middle is the listener. */
    @Test
    fun theMiniMapCompressesDistance() {
        near(0f, miniMapRadius(0f))
        near(1f, miniMapRadius(MiniMapFarthest))
        near(1f, miniMapRadius(500f))
        assertTrue(miniMapRadius(2f) < miniMapRadius(5f) && miniMapRadius(5f) < miniMapRadius(20f))
        // From 7 m to 15 m (1 + d doubles from 8 to 16) is the same step as from 15 m to 31 m.
        near(miniMapRadius(15f) - miniMapRadius(7f), miniMapRadius(31f) - miniMapRadius(15f), 1e-4f)
        val dot = miniMapDot(30f, 40f, 0f)
        near(miniMapRadius(50f), kotlin.math.hypot(dot.x, dot.y), 1e-4f)
    }
}
