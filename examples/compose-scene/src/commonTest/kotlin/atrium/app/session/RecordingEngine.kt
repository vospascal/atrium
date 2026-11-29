package atrium.app.session

import atrium.app.SettingsStore
import atrium.engine.Command
import atrium.engine.Document
import atrium.engine.EditHistory
import atrium.engine.Engine
import atrium.engine.EngineException
import atrium.engine.NoHandle
import atrium.engine.Outcome
import atrium.engine.SceneDescription

/** A settings store that remembers nothing, for a [Session] under test. */
internal class Memory : SettingsStore {
    override fun read(key: String): String? = null
    override fun write(key: String, value: String) {}
}

/**
 * An engine that only records the commands a [Session] sends and the gesture each carries (null for
 * a plain `execute`). What the real engine does with them, the step it keeps and its name, is the
 * engine's own tests'; this one says every command changed the scene, names its steps by number and
 * gives back the description it is given, with a layer's place as `LayerPlace` set it.
 * [refusal] is thrown by the next command, as the engine would.
 */
internal class RecordingEngine(var scene: SceneDescription) : Engine(NoHandle) {
    val calls = mutableListOf<Pair<Command, String?>>()
    var refusal: EngineException? = null

    override fun execute(command: Command): Outcome = record(command, null)

    override fun executeMerged(command: Command, gesture: String): Outcome = record(command, gesture)

    private fun record(command: Command, gesture: String?): Outcome {
        refusal?.let { throw it }
        if (command is Command.LayerPlace) {
            scene = scene.copy(sources = scene.sources.map { sound -> sound.copy(layers = sound.layers.map { if (it.key == command.layer) it.copy(offset = command.place) else it }) })
        }
        calls += command to gesture
        return Outcome(changed = true, step = "step ${calls.size}", created = null)
    }

    override fun history(document: Document) = EditHistory(calls.indices.map { "step ${it + 1}" }, emptyList())

    override fun unsaved() = calls.isNotEmpty()

    override fun scene() = scene

    override fun sceneTime() = 0f

    override fun conditions(from: Float, to: Float, steps: UInt) = emptyList<atrium.engine.Conditions>()
}
