package atrium.app.session

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableStateOf
import atrium.engine.Command
import atrium.engine.Document
import atrium.engine.EditHistory
import atrium.engine.Engine
import atrium.engine.EngineException
import atrium.engine.LabCandidate
import atrium.engine.LabFader
import atrium.engine.LabPassage
import atrium.engine.LabRecording
import atrium.engine.LabRun
import atrium.engine.LabSettingKind
import atrium.engine.LabState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/**
 * The generator lab as the app holds it: the engine's lab state, read every frame, and what only
 * the screen knows, the recording's and the run's waveforms and the markers while they are dragged.
 *
 * Opening a recording, running the wind from its seed and building the passage take a moment, so
 * they run on [work], one at a time, off the UI thread; [busy] says what is under way. Everything
 * else is a quick call. [resumeScene] lets the scene's clock run, which the lab's voice plays on.
 */
@Stable
internal class LabBench(
    private val work: CoroutineScope,
    private val gestures: Gestures,
    private val engineOf: () -> Engine?,
    private val resumeScene: () -> Unit,
) {
    /** The engine's lab, as of the last frame; null with nothing playing. */
    var state by mutableStateOf<LabState?>(null)
        private set
    /** The steps of the mixer that can be undone and redone, as of the last frame: the lab's own history. */
    var history by mutableStateOf<EditHistory?>(null)
        private set
    var recording by mutableStateOf<LabRecording?>(null)
        private set
    var run by mutableStateOf<LabRun?>(null)
        private set

    /** The markers as dragged: the passage in the recording, and its start in the seeded run (s). */
    var referenceFrom by mutableStateOf(0f)
    var referenceTo by mutableStateOf(0f)
    var generatorCue by mutableStateOf(0f)
    var passageName by mutableStateOf("Gust 1")

    /** What is being made, while something is. */
    var busy by mutableStateOf<String?>(null)
        private set
    /** Why the last thing asked for did not happen; null once one does. */
    var failure by mutableStateOf<String?>(null)
        private set
    /** Where the session was last saved. */
    var savedTo by mutableStateOf<String?>(null)
        private set

    /** Whether the Lab has the keys: space plays and pauses it, R, P and W switch. */
    var focused by mutableStateOf(false)
    /** The Behaviour panel starts closed. */
    var behaviourOpen by mutableStateOf(false)

    private var engineSeen: Engine? = null

    /** How long the passage is: the recording's stretch between its markers (s). */
    val passageSeconds: Float get() = (referenceTo - referenceFrom).coerceAtLeast(0f)

    /** Read the engine's lab; a new scene starts an empty one. Called every frame while the Lab shows. */
    fun refresh() {
        val engine = engineOf()
        if (engine !== engineSeen) {
            engineSeen = engine
            recording = null
            run = null
            failure = null
            savedTo = null
        }
        state = engine?.labState()
        history = engine?.history(Document.LAB)
    }

    fun openRecording(file: String) = make("Opening the recording…") { engine ->
        engine.execute(Command.LabOpenRecording(file))
        val opened = engine.labRecording() ?: return@make
        recording = opened
        val seconds = opened.waveform.seconds
        referenceFrom = (seconds * .4f).coerceAtLeast(0f)
        referenceTo = (referenceFrom + DefaultPassage).coerceAtMost(seconds)
        if (run == null) runFrom(engine, state?.seed ?: 1u)
    }

    /** Run the working wind from [seed] and draw it; a marked passage plays from it. */
    fun seed(seed: UInt) = make("Running the wind from seed $seed…") { engine -> runFrom(engine, seed) }

    private fun runFrom(engine: Engine, seed: UInt) {
        engine.execute(Command.LabGeneratorRun(seed))
        val made = engine.labRun() ?: return
        run = made
        if (state?.passage == null) generatorCue = made.moves.firstOrNull()?.seconds ?: 0f
    }

    /** Name and keep the markers' passage, and loop it. */
    fun markPassage() = make("Running the wind to the cue…") { engine ->
        engine.execute(Command.LabMarkPassage(LabPassage(passageName, referenceFrom, referenceTo, generatorCue)))
    }

    fun togglePlay() {
        val playing = state?.playing == true
        if (!playing) resumeScene()
        make(null) { engine -> engine.execute(Command.LabPlay(!playing)) }
    }

    /** Start the marked passage again from its cues, playing. */
    fun replay() {
        resumeScene()
        make(null) { engine -> engine.execute(Command.LabReplay) }
    }

    fun loop(looping: Boolean) = call { execute(Command.LabLooping(looping)) }

    fun hear(candidate: LabCandidate) = call { execute(Command.LabHear(candidate)) }

    /** Set one strip of the mixer. A fader dragged is one step of the lab's undo, as a slider in the scene is. */
    fun fader(fader: LabFader) = call {
        val command = Command.LabFaderSet(fader)
        val gesture = gestures.named("fader:${fader.layer}")
        if (gesture == null) execute(command) else executeMerged(command, gesture)
    }

    /** Take the mixer back one step. */
    fun undoMix() = call { execute(Command.EditUndo(Document.LAB)) }

    /**
     * Set the working wind's setting [name]. A level or colour setting is heard at once; a timing
     * setting runs the wind from its seed again, which takes a moment.
     */
    fun setting(name: String, value: Float, kind: LabSettingKind) {
        if (kind == LabSettingKind.TIMING) make("Running the wind to the cue…") { it.execute(Command.LabSettingSet(name, value)) }
        else call { execute(Command.LabSettingSet(name, value)) }
    }

    fun runFreely(runFreely: Boolean) = make("Running the wind…") { it.execute(Command.LabRunFreely(runFreely)) }

    /** Measure each candidate alone and trim the generators to the reference. */
    fun matchLevels() {
        resumeScene()
        make(null) { it.execute(Command.LabMatchLevels) }
    }

    fun holdLevelMatch(hold: Boolean) = call { execute(Command.LabHoldLevelMatch(hold)) }

    fun pinNote(text: String) = call { execute(Command.LabPinNote(text)) }

    fun question(text: String) = call { execute(Command.LabQuestion(text)) }

    fun verdict(text: String) = call { execute(Command.LabVerdict(text)) }

    fun save() = call {
        execute(Command.LabSave)
        savedTo = labState().sessionFile
    }

    /** Open the saved session again, with its recording, passage, seed and settings. */
    fun reopen() = make("Reopening the session…") { engine ->
        engine.execute(Command.LabReopen)
        recording = engine.labRecording()
        run = engine.labRun()
        engine.labState().passage?.let { passage ->
            passageName = passage.name
            referenceFrom = passage.referenceFrom
            referenceTo = passage.referenceTo
            generatorCue = passage.generatorCue
        }
    }

    private fun call(action: Engine.() -> Unit) {
        val engine = engineOf() ?: return
        failure = try {
            engine.action()
            null
        } catch (refused: EngineException) {
            refused.message
        }
    }

    private fun make(label: String?, action: (Engine) -> Unit) {
        val engine = engineOf() ?: return
        work.launch {
            if (label != null) busy = label
            failure = try {
                action(engine)
                null
            } catch (refused: EngineException) {
                refused.message
            } finally {
                if (label != null) busy = null
            }
        }
    }

    companion object {
        /** How long a passage the markers first hold (s): a gust with its lead-in and tail. */
        const val DefaultPassage = 7f
    }
}
