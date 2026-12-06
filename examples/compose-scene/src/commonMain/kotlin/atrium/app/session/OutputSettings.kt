package atrium.app.session

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import atrium.app.SettingsStore
import atrium.app.player.ReceiverSearch
import atrium.app.player.needsStereoAsk
import atrium.app.player.uniqueName
import atrium.engine.Command
import atrium.engine.Engine
import atrium.engine.EngineException
import atrium.engine.HeadTracker
import atrium.engine.ListeningSetup
import atrium.engine.NetworkReceiver
import atrium.engine.SpeakerChannel
import atrium.engine.setupCheck
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** A receiver on the network the sound is sent to: [address] is what the engine is told, [name] what is shown. */
internal data class PlayOn(val address: String, val name: String) {
    constructor(receiver: NetworkReceiver) : this(receiver.address, receiver.name)
}

/**
 * How the person listens, as they keep it: the listening setups saved by name, the one chosen, and where the
 * sound goes (this computer or a receiver). The two are chosen apart: a setup says how it should sound, play
 * on says where it is sent, and neither reaches into the other.
 *
 * Both belong to the person and not to a scene (a scene says what is heard, not what it is heard through),
 * so all of it outlives a scene and a restart, and every scene starts on them: [Session.startEngine] hands
 * them to the engine as it is made, so the scene is built once. With nothing playing a choice is only kept.
 * While a scene plays a choice, or a Save of the setup in use, is one `output.listen` and builds the scene
 * again, which with a receiver can take seconds (it pairs and opens a stream), so it runs on [work], off the
 * UI thread. [engineOf] is the engine that plays now, [tell] sends a command that is never a step of the
 * scene, [rebuilt] takes over what the engine says of the scene after it was built again, and [followTracker]
 * gives the head tracker the chosen setup names to the session.
 *
 * The calibration and the head tracker are the setup's: they are applied with it, so a setup made for
 * headphones brings the headphones' calibration and tracker along.
 */
@Stable
internal class OutputSettings(
    private val store: SettingsStore,
    private val work: CoroutineScope,
    private val engineOf: () -> Engine?,
    private val tell: (Command) -> Unit,
    private val rebuilt: (Engine) -> Unit,
    private val followTracker: (HeadTracker?) -> Unit = {},
) {
    /** The saved setups, in the order they are listed; a name is how one is told from another. There is always one. */
    var setups by mutableStateOf(decodeSetups(store.read(SetupsKey))?.takeIf { it.isNotEmpty() } ?: defaultSetups())
        private set

    private var selectedName by mutableStateOf(store.read(SelectedKey))

    /** The setup every scene plays on: the one chosen, or the first when none was or the one chosen is gone. */
    val selected: ListeningSetup get() = setups.firstOrNull { it.name == selectedName } ?: setups.first()

    /** Where the sound goes: a receiver, or null for this computer. */
    var playOn by mutableStateOf(store.read(PlayOnKey)?.takeIf { it.isNotEmpty() }?.let { PlayOn(it, store.read(PlayOnNameKey) ?: it) })
        private set

    /** The setup the playing engine was built on or last switched to; null with nothing playing. */
    var playing by mutableStateOf<ListeningSetup?>(null)
        internal set

    /** The receiver the playing engine sends to; null when it plays on this computer, or nothing plays. */
    var playingOn by mutableStateOf<PlayOn?>(null)
        internal set

    /** Whether a choice is being sent to the engine, which takes a moment: the cards say so. */
    var switching by mutableStateOf(false)
        private set

    /** Why the last switch did not happen, or why the receiver asked for at the start plays on this computer; null otherwise. */
    var failure by mutableStateOf<String?>(null)
        private set

    /** Whether a Save is being tried on the playing engine: the setup in use is only kept once the engine accepts it. */
    var saving by mutableStateOf(false)
        private set

    /** The AirPlay and Google Cast receivers on the network, found when asked; no scene needs to play. */
    val receivers = ReceiverSearch()

    /**
     * Whether the chosen setup is cast as its front pair: the sound goes to a receiver that takes stereo only and the
     * setup's layout is larger. A receiver the network has not been asked about yet is not known to, and not counted.
     */
    val castInStereo: Boolean
        get() {
            val chosen = playOn ?: return false
            if (engineOf() != null && playingOn == null) return false
            val receiver = receivers.found?.firstOrNull { it.address == chosen.address } ?: return false
            return needsStereoAsk(receiver, selected)
        }

    /** The calibration of the chosen setup: how loud this output plays full scale, in dB SPL, or null for none. */
    val calibration: Float? get() = selected.calibration

    /**
     * Choose [setup] (one of [setups]) from now on: the scene that plays, and every scene started after it. The
     * engine's refusal is shown in [failure] and nothing changes.
     */
    fun choose(setup: ListeningSetup) {
        if (switching || (setup.name == selected.name && (engineOf() == null || playing == setup))) return
        failure = null
        if (engineOf() == null) {
            keepChoice(setup.name)
            return
        }
        listen(setup, playOn) { reason ->
            failure = reason
            if (reason == null) keepChoice(setup.name)
        }
    }

    /** Send the sound to [receiver], or with null to this computer, from now on. The engine's refusal is shown in [failure]. */
    fun chooseReceiver(receiver: PlayOn?) {
        if (switching || (receiver == playOn && (engineOf() == null || receiver == playingOn))) return
        failure = null
        if (engineOf() == null) {
            keepPlayOn(receiver)
            return
        }
        listen(selected, receiver) { reason ->
            failure = reason
            if (reason == null) keepPlayOn(receiver)
        }
    }

    /**
     * Keep [setup] as saved, in place of the one called [replacing] or, with null, as a new one at the end. It
     * is judged first (see [setupRefusal]). The setup in use plays now, so it is tried on the engine before it
     * is kept, and the engine's own refusal comes back the same way. [whenDone] is told once it is kept (null)
     * or why it was not.
     */
    fun save(setup: ListeningSetup, replacing: String?, whenDone: (failure: String?) -> Unit) {
        if (saving) return
        val refusal = setupRefusal(setup, setups.map { it.name }.filter { it != replacing })
        if (refusal != null) {
            whenDone(refusal)
            return
        }
        if (replacing == null || replacing != selected.name || engineOf() == null) {
            keep(setup, replacing)
            whenDone(null)
            return
        }
        saving = true
        listen(setup, playOn) { reason ->
            saving = false
            if (reason == null) keep(setup, replacing)
            whenDone(reason)
        }
    }

    /**
     * Calibrate the setup in use to [fullScaleDbSpl] (null for none) and keep it with that setup. Unlike a Save it
     * builds nothing again: the playing scene is only told its new calibration, so a slider can be dragged.
     */
    fun calibrate(fullScaleDbSpl: Float?) {
        val setup = selected
        if (setup.calibration == fullScaleDbSpl) return
        val calibrated = setup.copy(calibration = fullScaleDbSpl)
        keep(calibrated, setup.name)
        if (playing?.name == setup.name) playing = calibrated
        if (engineOf() != null) tell(Command.OutputCalibration(fullScaleDbSpl))
    }

    /** Why the setup called [name] cannot be forgotten, or null when it can: the one in use is what plays. */
    fun deleteRefusal(name: String): String? =
        "$name is in use: choose another setup first.".takeIf { name == selected.name }

    /** Forget the setup called [name], unless it is the one in use ([deleteRefusal]). */
    fun delete(name: String) {
        if (deleteRefusal(name) != null) return
        setups = setups.filter { it.name != name }
        store.write(SetupsKey, encodeSetups(setups))
    }

    /** Call the setup [name] [to] instead. Null when it is, else why not. */
    fun rename(name: String, to: String): String? {
        val setup = setups.firstOrNull { it.name == name } ?: return "There is no setup called $name."
        if (to == name) return null
        val renamed = setup.copy(name = to)
        val refusal = setupRefusal(renamed, setups.map { it.name }.filter { it != name })
        if (refusal != null) return refusal
        keep(renamed, name)
        // The engine plays the same setup under another name: nothing to rebuild.
        if (playing?.name == name) playing = renamed
        return null
    }

    /** A copy of the setup [name] beside it, under a name of its own ("Desk 2"). It is not chosen. */
    fun duplicate(name: String) {
        val setup = setups.firstOrNull { it.name == name } ?: return
        val copy = setup.copy(name = uniqueName(name, setups.map { it.name }))
        val index = setups.indexOf(setup)
        setups = setups.take(index + 1) + copy + setups.drop(index + 1)
        store.write(SetupsKey, encodeSetups(setups))
    }

    /**
     * Play a short sound from [channel] alone, to hear where it stands. Only the playing setup has its
     * speakers to play it from. Null when it plays, else why not: the engine refuses a speaker the setup lacks.
     */
    fun testSpeaker(channel: SpeakerChannel): String? {
        val running = engineOf() ?: return "Play a scene first."
        return try {
            running.execute(Command.OutputTestSpeaker(channel))
            null
        } catch (_: EngineException.CommandQueueFull) {
            // The audio thread is behind: the next press catches up.
            null
        } catch (refused: EngineException) {
            refused.message
        }
    }

    /** The setup and the receiver a scene that starts now is built on. */
    internal fun forNextScene(): Pair<ListeningSetup, PlayOn?> = selected to playOn

    /**
     * A scene was built on [setup] and [receiver]: what plays is that. A receiver that did not answer is given up
     * for this computer by the engine, and [Engine.receiverFailure] says why; it is kept as the choice, so asking
     * again tries it again.
     */
    internal fun started(running: Engine, setup: ListeningSetup, receiver: PlayOn?) {
        val unanswered = running.receiverFailure()
        playing = setup
        playingOn = receiver.takeIf { unanswered == null }
        failure = unanswered
    }

    /** Give a scene that just started what the chosen setup carries: the calibration (its full scale is the scene's own, so the gain is worked out again). */
    internal fun followSetup() {
        selected.calibration?.let { tell(Command.OutputCalibration(it)) }
    }

    /**
     * Send [setup] and [receiver] to the playing engine, off the UI thread, and say how it went to [whenDone] (the
     * reason it did not, or null). Once it is done the scene is read again, as the engine built it again, and told
     * the calibration, which its full scale may have changed.
     */
    private fun listen(setup: ListeningSetup, receiver: PlayOn?, whenDone: (failure: String?) -> Unit) {
        val running = engineOf() ?: return
        switching = true
        work.launch {
            val reason = try {
                running.execute(Command.OutputListen(setup, receiver?.address))
                null
            } catch (refused: EngineException) {
                refused.message
            }
            val current = engineOf() === running
            if (reason == null && current) {
                playing = setup
                playingOn = receiver
            }
            whenDone(reason)
            switching = false
            if (current) {
                rebuilt(running)
                // The new scene has its own full scale, and takes the device's calibration from whoever sends it.
                if (reason == null) tell(Command.OutputCalibration(setup.calibration))
            }
        }
    }

    private fun keepChoice(name: String) {
        selectedName = name
        store.write(SelectedKey, name)
        followTracker(selected.headTracker)
    }

    private fun keepPlayOn(receiver: PlayOn?) {
        playOn = receiver
        store.write(PlayOnKey, receiver?.address ?: "")
        store.write(PlayOnNameKey, receiver?.name ?: "")
    }

    private fun keep(setup: ListeningSetup, replacing: String?) {
        val inUse = replacing != null && replacing == selected.name
        val index = setups.indexOfFirst { it.name == replacing }
        setups = if (index < 0) setups + setup else setups.toMutableList().also { it[index] = setup }
        store.write(SetupsKey, encodeSetups(setups))
        if (inUse) keepChoice(setup.name)
    }
}

/**
 * What is wrong with [setup], in words fit to show, or null when it can be saved: a name, one no other setup
 * ([taken]) has, and the engine's own check (`setupCheck`), so the editor refuses what it would, in its words.
 */
internal fun setupRefusal(setup: ListeningSetup, taken: Collection<String>): String? {
    if (setup.name.isBlank()) return "Name the setup."
    if (setup.name in taken) return "Another setup is called ${setup.name}."
    return setupCheck(setup)?.let { it.replaceFirstChar(Char::uppercase) + "." }
}

private const val SetupsKey = "listening.setups"
private const val SelectedKey = "listening.setup"
private const val PlayOnKey = "listening.playon"
private const val PlayOnNameKey = "listening.playon.name"
