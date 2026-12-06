package atrium.app.control

import androidx.compose.runtime.Composable
import androidx.compose.ui.InternalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.KeyEvent as ComposeKeyEvent
import androidx.compose.ui.input.pointer.PointerButton
import androidx.compose.ui.input.pointer.PointerButtons
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.semantics.SemanticsOwner
import androidx.compose.ui.platform.FrameRecomposer
import androidx.compose.ui.scene.ComposeScene
import androidx.compose.ui.unit.Density
import atrium.engine.UiException
import org.jetbrains.skia.Image
import java.awt.event.KeyEvent
import java.util.concurrent.Callable
import java.util.concurrent.ExecutionException
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * A [UiSurface] over a scene drawn without a window, for tests: the same semantics, pointer and key paths
 * as the real window, minus the AWT event hop that only the window has. The scene lives on a thread of
 * its own, as the window's lives on Swing's, so a request from another thread has to be marshalled.
 */
@OptIn(InternalComposeUiApi::class)
internal class SceneSurface(private val widthPixels: Int, private val heightPixels: Int, override val scale: Float, content: @Composable () -> Unit) : UiSurface, AutoCloseable {
    private var sceneThread: Thread? = null
    private val executor = Executors.newSingleThreadExecutor { task -> Thread(task, "test scene").also { sceneThread = it; it.isDaemon = true } }
    private val scene: ImageComposeScene = onUiThread { ImageComposeScene(widthPixels, heightPixels, Density(scale), content = content) }
    private var clock = 1_000_000_000L

    override val widthDp: Float get() = widthPixels / scale
    override val heightDp: Float get() = heightPixels / scale
    override val semanticsOwners: Collection<SemanticsOwner> get() = scene.semanticsOwners

    override fun <T> onUiThread(block: () -> T): T {
        if (Thread.currentThread() === sceneThread) return block()
        try {
            return executor.submit(Callable { block() }).get(UiTimeoutSeconds, TimeUnit.SECONDS)
        } catch (failed: ExecutionException) {
            val cause = failed.cause ?: failed
            throw if (cause is UiException) cause else UiException.Failed(cause.message ?: cause.toString())
        }
    }

    override fun pointer(action: PointerAction) {
        val at = Offset(action.x * scale, action.y * scale)
        val primary = PointerButtons(isPrimaryPressed = true)
        when (action) {
            is PointerAction.Move -> scene.sendPointerEvent(PointerEventType.Move, at, timeMillis = clock / 1_000_000, buttons = if (action.held != null) primary else PointerButtons())
            is PointerAction.Press -> scene.sendPointerEvent(PointerEventType.Press, at, timeMillis = clock / 1_000_000, buttons = primary, button = PointerButton.Primary)
            is PointerAction.Release -> scene.sendPointerEvent(PointerEventType.Release, at, timeMillis = clock / 1_000_000 + 40, buttons = PointerButtons(), button = PointerButton.Primary)
            is PointerAction.Scroll -> scene.sendPointerEvent(PointerEventType.Scroll, at, scrollDelta = Offset(action.scrollX, action.scrollY))
        }
        clock += 8_000_000
    }

    override fun key(action: KeyAction): Boolean {
        val handled = scene.sendKeyEvent(composeKey(action, KeyEventType.KeyDown))
        scene.sendKeyEvent(composeKey(action, KeyEventType.KeyUp))
        return handled
    }

    /** Each character as the AWT key-typed event a window's keyboard makes, which is what a text field takes text from. */
    @OptIn(InternalComposeUiApi::class)
    override fun type(text: String) {
        val source = javax.swing.JPanel()
        for (character in text) {
            val typed = KeyEvent(source, KeyEvent.KEY_TYPED, clock / 1_000_000, 0, KeyEvent.VK_UNDEFINED, character)
            scene.sendKeyEvent(ComposeKeyEvent(Key(KeyEvent.VK_UNDEFINED), KeyEventType.Unknown, character.code, nativeEvent = typed))
            clock += 8_000_000
        }
    }

    @OptIn(InternalComposeUiApi::class)
    private fun composeKey(action: KeyAction, type: KeyEventType) = ComposeKeyEvent(
        key = Key(action.code),
        type = type,
        codePoint = if (action.character == KeyEvent.CHAR_UNDEFINED) 0 else action.character.code,
        isCtrlPressed = KeyModifier.Control in action.modifiers,
        isMetaPressed = KeyModifier.Meta in action.modifiers,
        isAltPressed = KeyModifier.Alt in action.modifiers,
        isShiftPressed = KeyModifier.Shift in action.modifiers,
    )

    override fun picture(): Image = scene.render(clock)

    /**
     * Three frames, each composed and laid out but not drawn: the tree a test reads comes from layout, and
     * drawing a 1240 × 2600 page in software was nearly all of a test's time (a setup editor test took 11 s,
     * three frames for every press and inspect). [picture] still draws.
     */
    override fun settle() {
        repeat(3) {
            onUiThread {
                clock += 16_000_000
                frameRecomposer.performFrame(clock)
                innerScene.measureAndLayout()
            }
        }
    }

    // ImageComposeScene offers a frame only with its drawing; its two halves are taken from it here.
    private val frameRecomposer: FrameRecomposer = sceneField("frameRecomposer")
    private val innerScene: ComposeScene = sceneField("scene")

    private fun <T> sceneField(name: String): T {
        val field = ImageComposeScene::class.java.getDeclaredField(name).apply { isAccessible = true }
        @Suppress("UNCHECKED_CAST")
        return field.get(scene) as T
    }

    override fun close() {
        onUiThread { scene.close() }
        executor.shutdownNow()
    }
}
