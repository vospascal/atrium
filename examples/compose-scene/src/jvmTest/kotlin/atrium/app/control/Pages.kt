package atrium.app.control

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import atrium.app.AgentControl
import atrium.engine.Command
import atrium.engine.Engine

/*
 * What the page tests share: pressing a node by its id, waiting for what runs off the UI thread, and reading
 * the commands the recording engine was sent. Every press is a click at the node's centre over the control
 * channel, as a hand would.
 */

internal fun AppFixture.node(id: String): InspectedNode = inspect().firstOrNull { it.id == id } ?: error("no node `$id`; there is ${inspect().map { it.id }}")

internal fun AppFixture.has(id: String): Boolean = inspect().any { it.id == id }

/** The words a node says (a label's text), or its name. */
internal fun AppFixture.said(id: String): String = node(id).name

/** What is typed into a field, or the words a node says of its state (a menu row's reason, a chip's hint). */
internal fun AppFixture.detail(id: String): String? = node(id).state.detail

internal fun AppFixture.press(id: String) {
    val target = node(id)
    ask("ui.click", """{"x":${target.rect.centreX},"y":${target.rect.centreY}}""")
}

internal fun AppFixture.typeInto(id: String, text: String) {
    press(id)
    ask("ui.type", """{"text":${jsonString(text)}}""")
}

/** Put [text] in a field in place of what it holds: the caret to the end, what is there taken back, then the new text typed. */
internal fun AppFixture.replaceText(id: String, text: String) {
    press(id)
    ask("ui.key", """{"key":"End"}""")
    repeat((detail(id) ?: "").length) { ask("ui.key", """{"key":"Backspace"}""") }
    ask("ui.type", """{"text":${jsonString(text)}}""")
}

private fun jsonString(text: String) = "\"" + text.replace("\\", "\\\\").replace("\"", "\\\"") + "\""

internal fun AppFixture.drag(id: String, byX: Double, byY: Double) {
    val target = node(id)
    ask("ui.drag", """{"from":{"x":${target.rect.centreX},"y":${target.rect.centreY}},"to":{"x":${target.rect.centreX + byX},"y":${target.rect.centreY + byY}}}""")
}

/** Waits until [done] holds, for what runs off the UI thread; fails after three seconds. */
internal fun AppFixture.until(what: String, done: () -> Boolean) {
    val deadline = System.currentTimeMillis() + 3000
    while (!done()) {
        check(System.currentTimeMillis() < deadline) { "never: $what; ${inspect().map { it.id }}" }
        Thread.sleep(20)
    }
}

/**
 * Open the Settings tab, then its page [page] (`room-setup`): from its sidebar in a wide window, or its list in a
 * narrow one, where `listening` (the two choices) is the list itself.
 */
internal fun AppFixture.openPage(page: String) {
    app.editing = false
    val tab = inspect().first { it.role == "tab" && it.name == "Settings" }
    ask("ui.click", """{"x":${tab.rect.centreX},"y":${tab.rect.centreY}}""")
    if (has("settings.$page")) press("settings.$page")
}

internal fun AppFixture.commands(): List<Command> = engine.calls.map { it.first }

internal inline fun <reified C : Command> AppFixture.sent(): List<C> = commands().filterIsInstance<C>()

/** An agent control that is only a switch and a port: turning it on gives [PortWhenOn]. */
internal class SwitchControl : AgentControl {
    override var port: Int? by mutableStateOf(null)
    override var failure: String? by mutableStateOf(null)

    override fun turn(on: Boolean) {
        port = if (on) PortWhenOn else null
    }

    override fun attach(engine: Engine) = Unit

    override fun detach(engine: Engine) = Unit

    companion object {
        const val PortWhenOn = 41233
    }
}
