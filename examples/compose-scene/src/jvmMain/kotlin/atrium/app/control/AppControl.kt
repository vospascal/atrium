package atrium.app.control

import atrium.engine.UiControl
import atrium.engine.UiException
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image
import java.io.File

/**
 * A picture of the app at a size and in a theme the window does not have: [widthDp] by [heightDp] at
 * [scale] pixels to a dp, `light` or `dark`.
 */
internal data class PictureRequest(val widthDp: Int, val heightDp: Int, val scale: Float, val theme: String)

/**
 * The app's side of the control channel: what `ui.inspect`, `ui.screenshot`, `ui.click`, `ui.key`,
 * `ui.type`, `ui.drag` and `ui.scroll` do to the [surface] they look at. A request arrives on a thread
 * of the server, and each step that touches the window runs on the UI thread, with a wait between
 * for what the input changed to be drawn; the thread never waits while holding it.
 *
 * [refresh] runs first on the UI thread, before a request reads the window, to take over what the
 * engine now says (an edit made over the channel changes the engine, not the panels). [paint] draws
 * the app at a size and theme of its own for a screenshot that asks for one; a screenshot that asks
 * for none is the window itself.
 */
internal class AppControl(
    private val surface: UiSurface,
    private val refresh: () -> Unit,
    private val paint: (PictureRequest) -> Image,
) : UiControl {
    private var pictures = 0

    override fun handle(method: String, paramsJson: String): String =
        try {
            val params = parseJson(paramsJson) as? Map<*, *> ?: throw UiException.Failed("the params must be a JSON object")
            @Suppress("UNCHECKED_CAST")
            writeJson(answer(method, params as Map<String, Any?>))
        } catch (failed: UiException) {
            throw failed
        } catch (failed: Throwable) {
            // Anything but a UiException would make Rust panic when it came back out of Kotlin.
            throw UiException.Failed(failed.message ?: failed.toString())
        }

    private fun answer(method: String, params: Map<String, Any?>): Any? = when (method) {
        "ui.inspect" -> inspectReply(params)
        "ui.screenshot" -> screenshotReply(params)
        "ui.click" -> clickReply(params)
        "ui.key" -> keyReply(params)
        "ui.type" -> typeReply(params)
        "ui.drag" -> dragReply(params)
        "ui.scroll" -> scrollReply(params)
        else -> throw UiException.Failed("this app does not answer `$method`; it answers ui.inspect, ui.screenshot, ui.click, ui.key, ui.type, ui.drag and ui.scroll")
    }

    /** The window as it is now, after a frame has applied whatever changed. */
    private fun look(panel: String? = null): Inspection {
        surface.settle()
        return surface.onUiThread {
            refresh()
            inspect(surface.semanticsOwners, surface.scale, surface.widthDp, surface.heightDp, panel)
        }
    }

    private fun inspectReply(params: Map<String, Any?>): Any? = look(params.text("panel")).toJson()

    private fun clickReply(params: Map<String, Any?>): Any? {
        val role = params.text("role")
        val button = when (val named = params.text("button")?.lowercase()) {
            null, "left" -> MouseButton.Left
            "right" -> MouseButton.Right
            "middle" -> MouseButton.Middle
            else -> throw UiException.Failed("`$named` is not a button: use left, right or middle")
        }
        surface.settle()
        val spot = surface.onUiThread {
            refresh()
            val nodes = { inspect(surface.semanticsOwners, surface.scale, surface.widthDp, surface.heightDp, null).nodes }
            val target = params.text("target")
            when {
                target != null -> spotOf(target, role, nodes, "target")
                params.number("x") != null || params.number("y") != null ->
                    spotOf(mapOf("x" to params.number("x"), "y" to params.number("y")), null, nodes, "the point")
                else -> throw UiException.Failed("ui.click needs a target (a node's id or name) or both x and y")
            }
        }
        surface.onUiThread { clickAt(spot.x.toFloat(), spot.y.toFloat(), button) }
        surface.settle()
        return mapOf("clicked" to spot.node, "x" to spot.x, "y" to spot.y)
    }

    private fun clickAt(x: Float, y: Float, button: MouseButton) {
        surface.pointer(PointerAction.Move(x, y, held = null))
        surface.pointer(PointerAction.Press(x, y, button))
        surface.pointer(PointerAction.Release(x, y, button))
    }

    private fun dragReply(params: Map<String, Any?>): Any? {
        val role = params.text("role")
        surface.settle()
        val spots = surface.onUiThread {
            refresh()
            val nodes = { inspect(surface.semanticsOwners, surface.scale, surface.widthDp, surface.heightDp, null).nodes }
            spotOf(params["from"], role, nodes, "from") to spotOf(params["to"], null, nodes, "to")
        }
        val (from, to) = spots
        surface.onUiThread {
            surface.pointer(PointerAction.Move(from.x.toFloat(), from.y.toFloat(), held = null))
            surface.pointer(PointerAction.Press(from.x.toFloat(), from.y.toFloat(), MouseButton.Left))
        }
        // Small steps, as a hand moves a mouse: a drag starts where the pointer has crossed the touch slop,
        // so a long first step would start it far from what was pressed.
        val steps = (Math.hypot(to.x - from.x, to.y - from.y) / DragStepDp).toInt().coerceIn(MinDragSteps, MaxDragSteps)
        for (step in 1..steps) {
            val along = step / steps.toFloat()
            val x = (from.x + (to.x - from.x) * along).toFloat()
            val y = (from.y + (to.y - from.y) * along).toFloat()
            surface.onUiThread { surface.pointer(PointerAction.Move(x, y, held = MouseButton.Left)) }
        }
        surface.onUiThread { surface.pointer(PointerAction.Release(to.x.toFloat(), to.y.toFloat(), MouseButton.Left)) }
        surface.settle()
        return mapOf("from" to from.node, "to" to to.node, "x" to to.x, "y" to to.y)
    }

    private fun scrollReply(params: Map<String, Any?>): Any? {
        surface.settle()
        val spot = surface.onUiThread {
            refresh()
            val nodes = { inspect(surface.semanticsOwners, surface.scale, surface.widthDp, surface.heightDp, null).nodes }
            val target = params.text("target")
            if (target != null) spotOf(target, params.text("role"), nodes, "target") else spotOf(mapOf("x" to params.number("x"), "y" to params.number("y")), null, nodes, "the point")
        }
        val dx = params.number("dx") ?: 0.0
        val dy = params.number("dy") ?: 0.0
        if (dx == 0.0 && dy == 0.0) throw UiException.Failed("ui.scroll needs dx or dy, in wheel notches")
        surface.onUiThread {
            if (dy != 0.0) surface.pointer(PointerAction.Scroll(spot.x.toFloat(), spot.y.toFloat(), 0f, dy.toFloat()))
            if (dx != 0.0) surface.pointer(PointerAction.Scroll(spot.x.toFloat(), spot.y.toFloat(), dx.toFloat(), 0f))
        }
        surface.settle()
        return mapOf("scrolled" to spot.node, "x" to spot.x, "y" to spot.y)
    }

    private fun keyReply(params: Map<String, Any?>): Any? {
        val key = params.text("key") ?: throw UiException.Failed("ui.key needs a key: a name (Escape, Tab, ArrowLeft) or one character")
        val modifierNames = (params["modifiers"] as? List<*>)?.map { it.toString() } ?: emptyList()
        val action = keyActionOf(key, modifiersOf(modifierNames))
        val handled = surface.onUiThread { surface.key(action) }
        surface.settle()
        return mapOf("key" to key, "modifiers" to action.modifiers.map { it.name.lowercase() }, "handled" to handled)
    }

    private fun typeReply(params: Map<String, Any?>): Any? {
        val text = params.text("text") ?: throw UiException.Failed("ui.type needs the text to type")
        surface.onUiThread { surface.type(text) }
        surface.settle()
        return mapOf("typed" to text.length)
    }

    private fun screenshotReply(params: Map<String, Any?>): Any? {
        val own = look()
        val width = params.number("width")
        val height = params.number("height")
        val scale = params.number("scale")
        val theme = params.text("theme")?.lowercase()
        if (theme != null && theme != "light" && theme != "dark") throw UiException.Failed("`$theme` is not a theme: use light or dark")
        val shown = own.theme ?: "light"
        val live = width == null && height == null && scale == null && (theme == null || theme == shown)
        val path = params.text("path")?.let(::File) ?: defaultPicturePath(params)
        val reply = if (live) {
            // The window itself, drawn again: what is on screen.
            val image = surface.onUiThread { surface.picture() }
            write(image, path)
            mapOf("path" to path.path, "width" to own.widthDp, "height" to own.heightDp, "scale" to own.scale, "theme" to shown)
        } else {
            val request = PictureRequest(
                (width ?: own.widthDp).toInt().coerceIn(MinPicture, MaxPicture),
                (height ?: own.heightDp).toInt().coerceIn(MinPicture, MaxPicture),
                (scale ?: own.scale).toFloat().coerceIn(.5f, 4f),
                theme ?: shown,
            )
            val image = surface.onUiThread { paint(request) }
            write(image, path)
            mapOf("path" to path.path, "width" to request.widthDp, "height" to request.heightDp, "scale" to request.scale, "theme" to request.theme)
        }
        return reply
    }

    /** `<write root>/screenshots/screenshot-<seconds since 1970>-<n>.png`, with the write root the server passed. */
    private fun defaultPicturePath(params: Map<String, Any?>): File {
        val root = params.text("write_root") ?: throw UiException.Failed("there is no path and the request carries no write root to choose one in")
        return File(root, "screenshots/screenshot-${System.currentTimeMillis() / 1000}-${++pictures}.png")
    }

    private fun write(image: Image, path: File) {
        val data = image.encodeToData(EncodedImageFormat.PNG) ?: throw UiException.Failed("the picture could not be made into a PNG")
        path.absoluteFile.parentFile?.mkdirs()
        path.writeBytes(data.bytes)
    }

    private companion object {
        const val DragStepDp = 4.0
        const val MinDragSteps = 8
        const val MaxDragSteps = 150
        const val MinPicture = 100
        const val MaxPicture = 8000
    }
}

private fun Map<String, Any?>.text(key: String): String? = when (val value = this[key]) {
    null -> null
    is String -> value
    else -> throw UiException.Failed("`$key` must be text")
}

private fun Map<String, Any?>.number(key: String): Double? = when (val value = this[key]) {
    null -> null
    is Number -> value.toDouble()
    else -> throw UiException.Failed("`$key` must be a number")
}
