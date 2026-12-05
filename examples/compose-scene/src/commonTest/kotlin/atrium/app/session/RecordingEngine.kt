package atrium.app.session

import atrium.app.SettingsStore
import atrium.engine.Availability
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
 * [refusal] is thrown by the next command, as the engine would. A mute is kept in the description, as the
 * engine reports it, and [check] says every command can run, except an undo with no steps, a redo before any
 * undo was sent and what [unavailable] names, with the reason it gives.
 */
internal class RecordingEngine(var scene: SceneDescription) : Engine(NoHandle) {
    val calls = mutableListOf<Pair<Command, String?>>()
    var refusal: EngineException? = null

    /** Why the receiver asked for when the engine was made did not answer, as [receiverFailure] says it; null when it did. */
    var unanswered: String? = null

    /** The reason a command cannot run now, or null when it can: set by a test to draw a control disabled. */
    var unavailable: (Command) -> String? = { null }

    override fun execute(command: Command): Outcome = record(command, null)

    override fun executeMerged(command: Command, gesture: String): Outcome = record(command, gesture)

    private fun record(command: Command, gesture: String?): Outcome {
        refusal?.let { throw it }
        if (command is Command.SoundMute) {
            scene = scene.copy(sources = scene.sources.map { if (it.id == command.sound) it.copy(muted = command.muted) else it })
        }
        if (command is Command.LayerPlace) {
            scene = scene.copy(sources = scene.sources.map { sound -> sound.copy(layers = sound.layers.map { if (it.key == command.layer) it.copy(offset = command.place) else it }) })
        }
        calls += command to gesture
        return Outcome(changed = true, step = "step ${calls.size}", created = null)
    }

    override fun check(command: Command): Availability {
        val reason = unavailable(command) ?: when (command) {
            is Command.EditUndo -> "there is nothing to undo".takeIf { calls.isEmpty() }
            is Command.EditRedo -> "there is nothing to redo".takeIf { calls.none { it.first is Command.EditUndo } }
            else -> null
        }
        return Availability(reason == null, reason)
    }

    override fun history(document: Document) = EditHistory(calls.indices.map { "step ${it + 1}" }, emptyList())

    override fun unsaved() = calls.isNotEmpty()

    override fun scene() = scene

    override fun receiverFailure(): String? = unanswered

    override fun weather(): atrium.engine.Weather? = null

    override fun sceneTime() = 0f

    override fun conditions(from: Float, to: Float, steps: UInt) = emptyList<atrium.engine.Conditions>()
}
