package atrium.app.session

import androidx.compose.runtime.staticCompositionLocalOf

/**
 * What the hand is doing now, so that one drag is one undo step and two drags are two.
 *
 * A slider dragged or a sound moved sends many edits a second. The engine joins edits that carry
 * the same gesture name into one step, by the name alone, and ends a gesture when anything else
 * is done; it never looks at time. The controls say when a gesture begins (a press, the first
 * press of an arrow key) and when it ends (a release, the key let go), and [Session] names its
 * edits by it: the same name for every edit of one gesture, another for the next. Outside a
 * gesture, a click on a chip, an edit is a step of its own.
 */
internal class Gestures {
    private var gestures = 0
    private var batches = 0

    /** Whether a gesture is under way: a button or an arrow key is held. */
    var isOpen = false
        private set

    /** A press or a drag starts: whatever it edits is a step of its own, not one with the gesture before. */
    fun begin() {
        gestures++
        isOpen = true
    }

    /** An arrow key goes down: the first press begins a gesture, and the presses repeating while it is held join it. */
    fun beginUnlessOpen() {
        if (!isOpen) begin()
    }

    /** The button or key is let go. */
    fun end() {
        isOpen = false
    }

    /** What the gesture under way calls an edit of [what] (`level:wind`), or null outside one: that edit is a step of its own. */
    fun named(what: String): String? = if (isOpen) "$what:$gestures" else null

    /**
     * A name for the several edits that one action makes (a dragged-in folder regroups many
     * sounds), so that together they are one step, however soon the next action follows.
     */
    fun batch(what: String): String = "$what:batch${++batches}"
}

/** The gestures of the session the controls belong to; a control that is shown on its own has a set that nothing reads. */
internal val LocalGestures = staticCompositionLocalOf { Gestures() }
