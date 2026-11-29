package atrium.app.control

import androidx.compose.runtime.tooling.ComposeToolingApi
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.awt.ComposeWindow
import androidx.compose.ui.semantics.SemanticsOwner
import atrium.engine.UiException
import org.jetbrains.skia.Image
import org.jetbrains.skiko.SkiaLayer
import java.awt.Component
import java.awt.Container
import java.awt.event.InputEvent
import java.awt.event.KeyEvent
import java.awt.event.MouseEvent
import java.awt.event.MouseWheelEvent
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ExecutionException
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import javax.swing.SwingUtilities

/** A modifier key held while a key is pressed or a pointer acts. */
internal enum class KeyModifier(val mask: Int) {
    Meta(InputEvent.META_DOWN_MASK),
    Shift(InputEvent.SHIFT_DOWN_MASK),
    Alt(InputEvent.ALT_DOWN_MASK),
    Control(InputEvent.CTRL_DOWN_MASK),
}

internal fun Set<KeyModifier>.mask(): Int = fold(0) { mask, modifier -> mask or modifier.mask }

internal enum class MouseButton { Left, Middle, Right }

/** What a pointer does at ([x], [y]) dp from the window's top left. A scroll carries its [scrollY] and [scrollX] in wheel notches. */
internal sealed interface PointerAction {
    val x: Float
    val y: Float
    val modifiers: Set<KeyModifier>

    data class Move(override val x: Float, override val y: Float, val held: MouseButton?, override val modifiers: Set<KeyModifier> = emptySet()) : PointerAction
    data class Press(override val x: Float, override val y: Float, val button: MouseButton, override val modifiers: Set<KeyModifier> = emptySet()) : PointerAction
    data class Release(override val x: Float, override val y: Float, val button: MouseButton, override val modifiers: Set<KeyModifier> = emptySet()) : PointerAction
    data class Scroll(override val x: Float, override val y: Float, val scrollX: Float, val scrollY: Float, override val modifiers: Set<KeyModifier> = emptySet()) : PointerAction
}

/** A key as the keyboard sends it: the AWT key code, the character it types ([KeyEvent.CHAR_UNDEFINED] for none) and the modifiers held. */
internal data class KeyAction(val code: Int, val character: Char, val modifiers: Set<KeyModifier>)

/**
 * The window the control channel looks at and acts on, whether it is the app's real window or, in a
 * test, a scene drawn without one. Everything but [onUiThread] must be called on the UI thread, which
 * is where Compose keeps its tree; [onUiThread] is how the server's threads get there.
 */
internal interface UiSurface {
    /** Pixels to a dp. */
    val scale: Float

    /** The window's content, in dp. */
    val widthDp: Float
    val heightDp: Float

    /** The semantics of every layer of the window, which is where `ui.inspect` reads. */
    val semanticsOwners: Collection<SemanticsOwner>

    /** Run [block] on the UI thread and wait for what it returns, or fail with a reason if it takes longer than [UiTimeoutSeconds]. */
    fun <T> onUiThread(block: () -> T): T

    /** Send [action] into the window as a pointer does. */
    fun pointer(action: PointerAction)

    /** Press and let go of [action]'s key, typing its character, and say whether the window took it. */
    fun key(action: KeyAction): Boolean

    /** Type [text] into whatever has the keyboard. */
    fun type(text: String)

    /** What the window shows now, as an image. */
    fun picture(): Image

    /** Let the window act on what it was sent: draw frames until what the input changed is composed and laid out. */
    fun settle()
}

/** How long the server's thread waits for the UI thread; the server answers a request within 60 s or gives up. */
internal const val UiTimeoutSeconds = 30L

/**
 * Run [block] on Swing's event thread, where Compose Desktop keeps its window, and wait for the
 * answer. Anything [block] throws comes back as a [UiException.Failed] with its message.
 */
internal fun <T> onEventThread(block: () -> T): T {
    if (SwingUtilities.isEventDispatchThread()) return block()
    val answer = CompletableFuture<T>()
    SwingUtilities.invokeLater {
        try {
            answer.complete(block())
        } catch (failure: Throwable) {
            answer.completeExceptionally(failure)
        }
    }
    try {
        return answer.get(UiTimeoutSeconds, TimeUnit.SECONDS)
    } catch (_: TimeoutException) {
        throw UiException.Failed("the window did not answer within $UiTimeoutSeconds s; it may be busy or not showing")
    } catch (failed: ExecutionException) {
        val cause = failed.cause ?: failed
        if (cause is UiException) throw cause
        throw UiException.Failed(cause.message ?: cause.toString())
    }
}

/**
 * The app's window. A picture is the window's own layer drawn again (`SkiaLayer.screenshot`), and a
 * pointer or key is an AWT event given to the heavyweight canvas inside that layer (Skiko's `HardwareLayer`, an AWT `Canvas`),
 * where Skiko hands the listeners Compose Desktop adds to the layer (it forwards `addMouseListener` and
 * the others to the canvas): the same path as the mouse and keyboard, but without moving the real
 * pointer or needing the window to be the one with focus.
 */
@OptIn(ComposeToolingApi::class, ExperimentalComposeUiApi::class)
internal class WindowSurface(private val window: ComposeWindow) : UiSurface {
    private val layer: SkiaLayer
        get() = findLayer(window) ?: throw UiException.Failed("the window has no drawing surface yet; it is not showing")

    /** The component the listeners are on, which is where an event for the window goes. */
    private val input: Component
        get() = layer.components.firstOrNull { it is java.awt.Canvas } ?: layer

    override val scale: Float get() = layer.contentScale
    override val widthDp: Float get() = layer.width.toFloat()
    override val heightDp: Float get() = layer.height.toFloat()
    override val semanticsOwners: Collection<SemanticsOwner> get() = window.semanticsOwners

    override fun <T> onUiThread(block: () -> T): T = onEventThread(block)

    override fun pointer(action: PointerAction) {
        val target = input
        val now = System.currentTimeMillis()
        val x = action.x.toInt()
        val y = action.y.toInt()
        val modifiers = action.modifiers.mask()
        when (action) {
            is PointerAction.Move -> {
                val down = action.held?.downMask() ?: 0
                val id = if (action.held == null) MouseEvent.MOUSE_MOVED else MouseEvent.MOUSE_DRAGGED
                target.dispatchEvent(MouseEvent(target, id, now, modifiers or down, x, y, 0, false, MouseEvent.NOBUTTON))
            }
            is PointerAction.Press ->
                target.dispatchEvent(MouseEvent(target, MouseEvent.MOUSE_PRESSED, now, modifiers or action.button.downMask(), x, y, 1, false, action.button.awt()))
            is PointerAction.Release -> {
                target.dispatchEvent(MouseEvent(target, MouseEvent.MOUSE_RELEASED, now, modifiers, x, y, 1, false, action.button.awt()))
                target.dispatchEvent(MouseEvent(target, MouseEvent.MOUSE_CLICKED, now, modifiers, x, y, 1, false, action.button.awt()))
            }
            is PointerAction.Scroll -> {
                val vertical = action.scrollY != 0f
                val notches = (if (vertical) action.scrollY else action.scrollX).toInt()
                val shifted = if (vertical) modifiers else modifiers or InputEvent.SHIFT_DOWN_MASK
                target.dispatchEvent(
                    MouseWheelEvent(target, MouseEvent.MOUSE_WHEEL, now, shifted, x, y, 0, false, MouseWheelEvent.WHEEL_UNIT_SCROLL, 1, notches),
                )
            }
        }
    }

    override fun key(action: KeyAction): Boolean {
        val target = input
        val modifiers = action.modifiers.mask()
        val now = System.currentTimeMillis()
        val pressed = KeyEvent(target, KeyEvent.KEY_PRESSED, now, modifiers, action.code, action.character)
        target.dispatchEvent(pressed)
        val typing = action.character != KeyEvent.CHAR_UNDEFINED && KeyModifier.Meta !in action.modifiers && KeyModifier.Control !in action.modifiers
        if (typing) target.dispatchEvent(KeyEvent(target, KeyEvent.KEY_TYPED, now, modifiers, KeyEvent.VK_UNDEFINED, action.character))
        target.dispatchEvent(KeyEvent(target, KeyEvent.KEY_RELEASED, now, modifiers, action.code, action.character))
        return pressed.isConsumed
    }

    override fun type(text: String) {
        val target = input
        for (character in text) {
            target.dispatchEvent(KeyEvent(target, KeyEvent.KEY_TYPED, System.currentTimeMillis(), 0, KeyEvent.VK_UNDEFINED, character))
        }
    }

    override fun picture(): Image {
        val bitmap = layer.screenshot() ?: throw UiException.Failed("the window could not be drawn: it is not showing yet")
        return Image.makeFromBitmap(bitmap)
    }

    override fun settle() {
        // A frame is where Compose applies what input changed; the window draws its own, but not while it is hidden or behind others.
        repeat(3) {
            onUiThread { window.renderImmediately() }
            Thread.sleep(25)
        }
    }

    private fun MouseButton.awt() = when (this) {
        MouseButton.Left -> MouseEvent.BUTTON1
        MouseButton.Middle -> MouseEvent.BUTTON2
        MouseButton.Right -> MouseEvent.BUTTON3
    }

    private fun MouseButton.downMask() = when (this) {
        MouseButton.Left -> InputEvent.BUTTON1_DOWN_MASK
        MouseButton.Middle -> InputEvent.BUTTON2_DOWN_MASK
        MouseButton.Right -> InputEvent.BUTTON3_DOWN_MASK
    }

    private fun findLayer(from: Component): SkiaLayer? {
        if (from is SkiaLayer) return from
        if (from is Container) from.components.forEach { child -> findLayer(child)?.let { return it } }
        return null
    }
}
