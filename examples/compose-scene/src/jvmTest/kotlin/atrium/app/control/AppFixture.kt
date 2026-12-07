package atrium.app.control

import atrium.app.AgentControl
import atrium.app.AppState
import atrium.app.AtriumScreens
import atrium.app.session.Memory
import atrium.app.ui.Appearance
import atrium.app.session.RecordingEngine
import atrium.engine.Bout
import atrium.engine.Document
import atrium.engine.EmitterKind
import atrium.engine.Position
import atrium.engine.SceneDescription
import atrium.engine.SceneFile
import atrium.engine.SceneKind
import atrium.engine.SoundLayer
import atrium.engine.SourceDescription
import atrium.engine.Take

/**
 * The editor with a scene open, in a scene drawn without a window: three sounds on the map (a frog and a
 * robin as one stream each, rain with a hiss and drops), an engine that records the commands it is sent, and
 * the control handler answering over it. No sound is played: the engine is a recorder. The window is wide
 * enough for the sidebar; [widthDp] below 720 gives the phone's layout, with its bottom tabs. A page that is long
 * (the setup editor) needs a window taller than [heightDp]'s 900: what is below the fold is not drawn and so not
 * in the tree.
 */
internal class AppFixture(heightDp: Int = 900, widthDp: Int = 1240, control: AgentControl? = null) : AutoCloseable {
    val frog = sound("frog", 0, "Frog", "Creatures", Position(5f, 3f, 0f))
    val robin = sound("robin", 1, "Robin", "Creatures/Birds", Position(-4f, 6f, 0f))
    val rain = sound(
        "rain", 2, "Rain", "Weather", Position(2f, -5f, 0f),
        listOf(SoundLayer("hiss", "hiss", 0f, false, false, null, "#ffca28", false), SoundLayer("drops", "drops", -6f, false, false, null, "#ffe69c", false)),
    )
    val engine = RecordingEngine(SceneDescription(SceneKind.NATURE, null, 60f, 60f, 20f, 50f, Position(0f, 0f, 0f), listOf(frog, robin, rain), emptyList(), emptyList()))
    val app = AppState(Memory(), "scenes").apply {
        session.play(SceneFile("meadow", "scenes/meadow.yaml", "Meadow", SceneKind.NATURE, savedByEditor = false, sounds = emptyList()))
        session.engine = engine
        // The recorder plays the scene on the first setup, as an engine started by the app would have been built.
        session.output.playing = session.output.selected
        session.description = engine.scene()
        session.history = engine.history(Document.SCENE)
        editing = true
        // Auto would follow the machine's own theme.
        look.appearance = Appearance.Light
    }
    val surface = SceneSurface(widthDp, heightDp, 1f) { AtriumScreens(app, app.look, control) }
    val control = AppControl(surface, refresh = {}, paint = { request -> paintApp(app, control, request) })

    /** Ask [method] with [params] as JSON, as the server does, and read the reply as a JSON tree. */
    fun ask(method: String, params: String = "{}"): Map<String, Any?> {
        @Suppress("UNCHECKED_CAST")
        return parseJson(control.handle(method, params)) as Map<String, Any?>
    }

    fun inspect(panel: String? = null): List<InspectedNode> {
        surface.settle()
        return surface.onUiThread { inspect(surface.semanticsOwners, surface.scale, surface.widthDp, surface.heightDp, panel).nodes }
    }

    override fun close() = surface.close()

    private fun sound(id: String, slot: Int, name: String, group: String, at: Position, layers: List<SoundLayer> = emptyList()) = SourceDescription(
        id, slot.toUShort(), 360f, -60f, name, group, "#ff6b35", at, 65f, 1f, EmitterKind.OBJECT, null, 0f, 360f, Position(1f, 0f, 0f),
        listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), layers, layers.isNotEmpty(), false,
    )
}
