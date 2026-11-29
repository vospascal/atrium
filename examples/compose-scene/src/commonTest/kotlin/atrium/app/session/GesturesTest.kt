package atrium.app.session

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** What names an edit for the drag it belongs to: the engine joins by this name alone, never by time. */
class GesturesTest {
    private val gestures = Gestures()

    /** A drag is many edits: all carry the one name. */
    @Test
    fun everyEditOfOneDragHasTheSameName() {
        gestures.begin()
        val names = List(20) { gestures.named("level:frog") }
        gestures.end()
        assertEquals(1, names.toSet().size)
        assertTrue(names.first() != null)
    }

    /** Two drags of the same slider are two steps, however soon the second follows the first. */
    @Test
    fun twoDragsOfTheSameThingHaveTwoNames() {
        gestures.begin()
        val first = gestures.named("level:frog")
        gestures.end()
        gestures.begin()
        val second = gestures.named("level:frog")
        gestures.end()
        assertNotEquals(first, second)
    }

    /** Outside a drag (a click on a chip) an edit has no name: it is a step of its own. */
    @Test
    fun anEditOutsideADragHasNoName() {
        assertNull(gestures.named("level:frog"))
        gestures.begin()
        gestures.end()
        assertNull(gestures.named("level:frog"))
    }

    /** An arrow key held down repeats: the repeats join the first press, and the next press is another gesture. */
    @Test
    fun anArrowKeyHeldIsOneGestureAndEachPressAnother() {
        gestures.beginUnlessOpen()
        val first = gestures.named("move:frog")
        gestures.beginUnlessOpen()
        gestures.beginUnlessOpen()
        assertEquals(first, gestures.named("move:frog"), "the repeats of a held key join its gesture")
        gestures.end()
        assertFalse(gestures.isOpen)
        gestures.beginUnlessOpen()
        assertNotEquals(first, gestures.named("move:frog"))
    }

    /** What one action edits in several places is one step whatever else is going on. */
    @Test
    fun aBatchHasAFreshNameEachTime() {
        assertNotEquals(gestures.batch("regroup"), gestures.batch("regroup"))
        gestures.begin()
        assertNotEquals(gestures.named("regroup"), gestures.batch("regroup"))
    }
}
