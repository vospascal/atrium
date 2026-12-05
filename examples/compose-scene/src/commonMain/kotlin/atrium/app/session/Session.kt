package atrium.app.session

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableStateOf
import atrium.engine.Availability
import atrium.engine.Command
import atrium.engine.Document
import atrium.engine.EditHistory
import atrium.engine.Engine
import atrium.engine.EngineException
import atrium.engine.HeadTracker
import atrium.engine.LoudnessMap
import atrium.engine.Outcome
import atrium.engine.Output
import atrium.engine.Position
import atrium.engine.Preset
import atrium.engine.Probe
import atrium.engine.SceneDescription
import atrium.engine.SceneFile
import atrium.engine.SceneKind
import atrium.engine.SoundLayer
import atrium.engine.SourceDescription
import atrium.engine.Telemetry
import atrium.engine.listPresets
import atrium.engine.listScenes
import atrium.engine.Conditions
import atrium.engine.PlannedTake
import atrium.engine.Weather
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import kotlin.time.Duration.Companion.seconds
import kotlin.time.TimeSource
import atrium.app.SettingsStore

/**
 * The one engine the app runs, shared by the player and the editor.
 *
 * Screens read its state and call [play], [stop] or the running [engine];
 * [RunSession] starts and closes engines to match. With [silent], every engine is
 * set to volume 0 as soon as it starts, for a run an agent drives while nobody listens.
 */
@Stable
internal class Session(private val store: SettingsStore, internal val silent: Boolean = false) {
    /** The scene asked for; a new request restarts even the same scene. */
    var request by mutableStateOf<PlayRequest?>(null)
        private set
    var engine by mutableStateOf<Engine?>(null)
        internal set
    var description by mutableStateOf<SceneDescription?>(null)
        internal set
    var outputs by mutableStateOf<List<Output>>(emptyList())
        internal set
    /** The newest frame; kept between frames so the screens never blank. */
    var telemetry by mutableStateOf<Telemetry?>(null)
        internal set
    var status by mutableStateOf("Nothing playing")
        internal set
    /** Why the requested scene did not start; null while starting or playing. */
    var failure by mutableStateOf<String?>(null)
        internal set
    /** The head tracker asked for. It outlives a scene: each engine gets it as it starts. */
    var headTracker by mutableStateOf<HeadTracker?>(null)
        private set
    /** Why the chosen tracker did not start; null while it runs or is off. */
    var headTrackingFailure by mutableStateOf<String?>(null)
        private set
    /**
     * The output last chosen in Settings. It belongs to this device and not to a scene, so it
     * outlives a scene and a restart: every scene starts on it when it can be played here.
     */
    var chosenOutput by mutableStateOf(outputSaved(store.read(OutputKey)))
        private set

    /** Whether the playing scene is paused: its clock, its plan and its weather stand still. */
    var paused by mutableStateOf(false)
        internal set

    /** Pause the playing scene, or play it on from where it stood: its clock, plan and weather stand still meanwhile. */
    fun togglePause() {
        engine ?: return
        val next = !paused
        tell(Command.TransportPause(next))
        paused = next
    }

    /** Seconds into the playing scene, as its timeline shows them; 0 with nothing playing. */
    fun sceneTime(): Double = engine?.sceneTime()?.toDouble() ?: 0.0

    /**
     * Move the playing scene to [seconds], as a playhead is dragged: every sound and the weather are
     * as they would be there. What the tracks heard belongs to the old moment, so they start again.
     */
    fun seek(seconds: Double) {
        engine ?: return
        tell(Command.TransportSeek(seconds.coerceAtLeast(0.0).toFloat()))
        tracks.clear()
        analysis.clear()
    }

    /** How fast the weather runs, 1 being as fast as the scene. */
    var weatherSpeed by mutableStateOf(1f)
        private set

    /** Let the weather run [speed] times as fast as the scene; the sounds keep their own pace. */
    fun runWeatherAt(speed: Float) {
        engine ?: return
        tell(Command.SceneWeatherSpeed(speed))
        weatherSpeed = speed
    }

    /** A new scene starts at the weather's own pace, playing. */
    internal fun resetTransport() {
        paused = false
        weatherSpeed = 1f
    }

    /** Which parts of the render are heard: all of them, unless one is being listened to alone. */
    var probe by mutableStateOf<Probe?>(null)
        internal set

    /** Let only what [next] names reach the output. It is the listener's own, like a mute: not saved, not undone. */
    fun listenTo(next: Probe) {
        tell(Command.OutputProbe(next))
        probe = next
    }

    /** The scene's weather story and bands, as the engine has them. */
    var weather by mutableStateOf<Weather?>(null)
        internal set

    /** The takes the plan has decided for the next minute, refreshed a few times a second. */
    var planned by mutableStateOf<List<PlannedTake>>(emptyList())
        internal set

    /** Let [next] move the place's conditions from now on; it is saved with the scene. */
    fun setWeather(next: Weather) {
        val running = engine ?: return
        edit(running, Command.SceneWeather(next), gestures.named("weather"), describing = false) ?: return
        weather = next
    }

    /** The conditions from [from] to [to] seconds around now, at [steps] moments; empty with nothing playing. */
    fun conditionsAround(from: Float, to: Float, steps: Int): List<Conditions> =
        engine?.conditions(from, to, steps.toUInt()).orEmpty()

    /** What every voice did over the last ten minutes, for the tracks under the map. */
    val tracks = TrackHistory()

    /** What the output sounded like over the last ten minutes, for the analysis under the map. */
    val analysis = AnalysisHistory()

    /**
     * What the held S key is doing, while it is held: the sounds heard alone, and the sounds that were
     * muted before it began, to be muted again when it lets go. The engine owns every mute (a sound's
     * [SourceDescription.muted]); this is the one thing about silence it does not: the engine has one
     * switch for a sound, and hearing alone borrows it, so what to give back is remembered here.
     */
    private var hearingAlone by mutableStateOf<HearingAlone?>(null)

    /** The sounds heard alone now (the held S key, or a strip's Solo); none while every sound sounds as its ear says. */
    val heardAlone: Set<String> get() = hearingAlone?.ids.orEmpty()

    /** Hear [soundId] alone with the others already heard alone, or take it out of them: a mixer strip's Solo. */
    fun toggleSolo(soundId: String) = hearAlone(if (soundId in heardAlone) heardAlone - soundId else heardAlone + soundId)

    /** Whether the playing scene was changed since it was opened or last saved, as the engine says after every edit. */
    var unsaved by mutableStateOf(false)
        internal set
    /** Why the last save did not work; null once one does. */
    var saveFailure by mutableStateOf<String?>(null)
        private set
    /** Counts saves, so that lists of scene files are read again after one. */
    var saves by mutableStateOf(0)
        private set

    /** The presets a sound can be made from, read when the library is first opened. */
    val presets: Result<List<Preset>> by lazy { runCatching { listPresets(PresetDirectory) } }
    /** Why the last audition or add did not work; null once one does. */
    var libraryFailure by mutableStateOf<String?>(null)
        private set

    /** What the hand is doing, so that an edit is named for the drag it belongs to; the controls announce it. */
    val gestures = Gestures()

    /** The checks of the controls, kept until the scene, its steps or the engine change. */
    private val checked = HashMap<Command, Availability>()
    private var checkedDescription: SceneDescription? = null
    private var checkedHistory: EditHistory? = null
    private var checkedEngine: Engine? = null

    /**
     * Whether [command] can run now, as the engine's own check says, with the reason when it cannot: a
     * control draws itself disabled with that reason instead of failing with a refusal. The answer is kept
     * until the scene's description, its steps or the engine change, which is when the answers can differ,
     * so a control may ask while it is drawn without asking the engine every frame.
     */
    fun can(command: Command): Availability {
        val running = engine ?: return Availability(false, "Nothing is playing")
        val now = description
        val steps = history
        if (now !== checkedDescription || steps !== checkedHistory || running !== checkedEngine) {
            checked.clear()
            checkedDescription = now
            checkedHistory = steps
            checkedEngine = running
        }
        return checked.getOrPut(command) { running.check(command) }
    }

    /** Why the engine last refused an edit or a command, in words fit to show; null once one is accepted. */
    var refusal by mutableStateOf<String?>(null)
        private set

    /** Building a sound decodes or measures it, which takes a moment: one at a time, off the UI thread. */
    private val building = CoroutineScope(SupervisorJob() + Dispatchers.Default.limitedParallelism(1))

    /** The generator lab, under the map; it builds in turn with every other build. */
    val lab = LabBench(building, gestures, { engine }) { if (paused) togglePause() }

    private var requests = 0

    fun play(scene: SceneFile) {
        request = PlayRequest(scene, ++requests)
    }

    /**
     * Start an empty scene of [kind] with no file yet: a nature scene in the meadow, a listening session
     * in the dry space; its place is chosen in the World panel after. It opens unsaved; saving names it,
     * as Save as does, in [directory].
     */
    fun playNew(kind: SceneKind, directory: String) {
        val title = if (kind == SceneKind.LISTENING) "Untitled listening session" else "Untitled nature scene"
        val untitled = SceneFile("untitled", "$directory/untitled.yaml", title, kind, savedByEditor = false, sounds = emptyList())
        request = PlayRequest(untitled, ++requests, NewScene(kind))
    }

    fun stop() {
        request = null
    }

    /** Whether [scene] is the one asked for: starting, playing, or failed to start. */
    fun isActive(scene: SceneFile) = request?.scene?.path == scene.path

    /**
     * Silence [sounds], or let them all sound again when every one is muted already, as a folder's ear
     * does. The mute is the engine's: it keeps it through undo and rebuilds, and the ears read it back
     * from the scene's description.
     */
    fun toggleMute(sounds: List<SourceDescription>) {
        val running = engine ?: return
        if (sounds.isEmpty()) return
        val muted = !sounds.all { it.muted }
        sounds.filter { it.muted != muted }.forEach { tell(Command.SoundMute(it.id, muted)) }
        description = running.scene()
    }

    /** Hear only the sounds [ids] for as long as a key is held; none gives every sound back as its ear says. */
    fun hearAlone(ids: Set<String>) {
        val running = engine ?: return
        val sounds = description?.sources ?: return
        val before = hearingAlone
        if (ids.isEmpty()) {
            hearingAlone = null
            before ?: return
            sounds.forEach { setMuted(it, it.id in before.mutedBefore) }
        } else if (before?.ids != ids) {
            val held = before ?: HearingAlone(emptySet(), sounds.filter { it.muted }.map { it.id }.toSet())
            hearingAlone = held.copy(ids = ids)
            sounds.forEach { setMuted(it, it.id !in ids) }
        } else {
            return
        }
        description = running.scene()
    }

    /** Tell the engine to mute [sound], or let it sound, when it is not so already. */
    private fun setMuted(sound: SourceDescription, muted: Boolean) {
        if (sound.muted != muted) tell(Command.SoundMute(sound.id, muted))
    }

    /** Set the level of the sound [soundId], in dB SPL at 1 m. */
    fun level(soundId: String, level: Float) {
        val running = engine ?: return
        edit(running, Command.SoundLevel(soundId, level), gestures.named("level:$soundId"))
    }

    /** Rests asked for while a handle is dragged; one coroutine applies the newest for each sound. */
    private val wantedGaps = Channel<WantedGap>(Channel.UNLIMITED)
    private var applyingGaps = false

    /**
     * Let the sound [soundId] rest between [shortest] and [longest] seconds between takes; both 0
     * is all the time. Switching between the two builds the sound again, which takes a moment, so
     * this runs off the UI thread, and while a handle is dragged only the newest value is sent.
     */
    fun gap(soundId: String, shortest: Float, longest: Float) {
        wantedGaps.trySend(WantedGap(soundId, shortest, longest, gestures.named("gap:$soundId")))
        if (applyingGaps) return
        applyingGaps = true
        building.launch {
            for (first in wantedGaps) {
                val newest = mutableMapOf(first.soundId to first)
                while (true) {
                    val more = wantedGaps.tryReceive().getOrNull() ?: break
                    newest[more.soundId] = more
                }
                val running = engine ?: continue
                for (wanted in newest.values) {
                    edit(running, Command.SoundGap(wanted.soundId, wanted.shortest, wanted.longest), wanted.gesture, describing = false)
                }
                if (engine === running) description = running.scene()
            }
        }
    }

    /** Let the sound [soundId] utter one take [fewest] to [most] times running before choosing another. */
    fun bout(soundId: String, fewest: Int, most: Int) {
        val running = engine ?: return
        edit(running, Command.SoundBout(soundId, fewest.toUInt(), most.toUInt()), gestures.named("bout:$soundId"))
    }

    /** The take being heard on its own, as the sound's id and the take, and when it was asked for. */
    private var heardTake by mutableStateOf<Pair<String, Int>?>(null)
    private var heardSince = TimeSource.Monotonic.markNow()

    /** Hear take [take] of [sound] on its own, once, just ahead of the listener; null stops it. */
    fun hearTake(sound: SourceDescription, take: Int?) {
        val running = engine ?: return
        heardTake = take?.let { sound.id to it }
        heardSince = TimeSource.Monotonic.markNow()
        val takeName = take?.let { sound.takes[it].name }
        building.launch {
            libraryFailure = try {
                running.execute(Command.AuditionTake(sound.id, takeName))
                null
            } catch (failure: EngineException) {
                failure.message
            }
        }
    }

    /**
     * Whether take [take] of the sound [soundId] is being heard on its own: asked for, and either
     * still being built or sounding from the audition voice.
     */
    fun isHearing(soundId: String, take: Int): Boolean {
        if (heardTake != (soundId to take)) return false
        val sounding = telemetry?.sources?.any { it.sound == null && it.take != null } == true
        return sounding || heardSince.elapsedNow() < BuildingTakes
    }

    /** How often take [take] of [sound] is chosen next to its others; 0 is never. */
    fun chance(sound: SourceDescription, take: Int, chance: Float) {
        val running = engine ?: return
        edit(running, Command.TakeChance(sound.id, sound.takes[take].name, chance), gesture = null)
    }

    /** Play [preset] just ahead of the listener to hear it before placing it, or stop with null. */
    fun audition(preset: String?) {
        val running = engine ?: return
        building.launch {
            libraryFailure = try {
                running.execute(Command.AuditionPreset(preset))
                null
            } catch (failure: EngineException) {
                failure.message
            }
        }
    }

    /**
     * Add a sound made from [preset] to the playing scene, at [at] where it was dropped or else
     * just ahead of the listener; [onAdded] gets its id once it sounds.
     */
    fun add(preset: String, at: Position? = null, onAdded: (id: String) -> Unit) {
        val running = engine ?: return
        building.launch {
            try {
                val added = running.execute(Command.SoundAdd(preset, at)).created
                libraryFailure = null
                if (engine === running) {
                    refresh(running)
                    added?.let(onAdded)
                }
            } catch (failure: EngineException) {
                libraryFailure = failure.message
            }
        }
    }

    /**
     * Add a copy of each of [sounds], a metre east of it or else where [places] puts it by sound
     * id, as one step; [onAdded] gets the copies' ids once they all sound.
     */
    fun duplicate(sounds: List<SourceDescription>, places: Map<String, Position> = emptyMap(), onAdded: (ids: Set<String>) -> Unit) {
        val running = engine ?: return
        if (sounds.isEmpty()) return
        val gesture = gestures.batch("duplicate")
        building.launch {
            val added = mutableSetOf<String>()
            libraryFailure = null
            for (sound in sounds) {
                try {
                    running.executeMerged(Command.SoundDuplicate(sound.id, places[sound.id]), gesture).created?.let { added += it }
                } catch (failure: EngineException) {
                    libraryFailure = failure.message
                }
            }
            if (engine === running && added.isNotEmpty()) {
                refresh(running)
                onAdded(added)
            }
        }
    }

    /**
     * Bring the loops [joining] onto the playhead of the loop [anchor], to the sample; each dips out
     * and back in for a few milliseconds so nothing clicks. It is where the sounds play, not what the
     * scene is: no step to undo and nothing to save, as loops loaded together start in step anyway.
     */
    fun playInStep(anchor: SourceDescription, joining: List<SourceDescription>) {
        val running = engine ?: return
        try {
            running.execute(Command.TransportPlayInStep(anchor.id, joining.map { it.id }))
        } catch (_: EngineException) {
            // Only a full command queue, or a description a moment out of date (the anchor just
            // removed or made to rest): the sounds play on as they were, and a second press tries again.
        }
    }

    /** Show [sound] as [name], in [color] (`#rrggbb`, or null for its voice's own) and under [group]. */
    fun identify(sound: SourceDescription, name: String, color: String?, group: String?) {
        val running = engine ?: return
        edit(running, Command.SoundIdentity(sound.id, name, color, group), gesture = null)
    }

    /**
     * Put each sound of [changes] under its new group (null for none), keeping its name and
     * colour, as one step: a sound dragged into a folder, a folder moved or renamed.
     */
    fun regroup(changes: List<Pair<SourceDescription, String?>>) {
        val running = engine ?: return
        if (changes.isEmpty()) return
        val gesture = gestures.batch("regroup")
        changes.forEach { (sound, group) ->
            edit(running, Command.SoundIdentity(sound.id, sound.name, sound.color, group), gesture, describing = false)
        }
        description = running.scene()
    }

    /**
     * Move each sound to where [places] puts it, by its id, while they are dragged: one step
     * however many sounds. The description is read again by [placed] when the drag ends.
     */
    fun move(places: Map<String, Position>) {
        val running = engine ?: return
        if (places.isEmpty()) return
        val ids = places.keys.sorted()
        val gesture = gestures.named("move:${ids.joinToString(",")}") ?: gestures.batch("move")
        places.forEach { (id, position) -> edit(running, Command.SoundPosition(id, position), gesture, describing = false) }
    }

    /** Move the listener to [position] while it is dragged: every sound is heard from there. */
    fun moveListener(position: Position) {
        val running = engine ?: return
        edit(running, Command.ListenerPosition(position), gestures.named("listener:move"), describing = false)
    }

    /** Turn the listener to face along [facing] while its handle is dragged. */
    fun faceListener(facing: Position) {
        val running = engine ?: return
        edit(running, Command.ListenerFacing(facing), gestures.named("listener:face"), describing = false)
    }

    /** Turn the sound [soundId] to face along [facing] while its handle is dragged. */
    fun face(soundId: String, facing: Position) {
        val running = engine ?: return
        edit(running, Command.SoundFacing(soundId, facing), gestures.named("face:$soundId"), describing = false)
    }

    /** Make the sound [soundId] go out [width] degrees wide, with [behind] dB heard behind it. */
    fun beam(soundId: String, width: Float, behind: Float) {
        val running = engine ?: return
        edit(running, Command.SoundBeam(soundId, width, behind), gestures.named("beam:$soundId"))
    }

    /** Make the sound [soundId] sound [size] wide, from 0 (a point) to 1 (all around). */
    fun size(soundId: String, size: Float) {
        val running = engine ?: return
        edit(running, Command.SoundSize(soundId, size), gestures.named("size:$soundId"))
    }

    /**
     * Make the ambient sound [soundId] come from an arc [degrees] wide, on the side its place lies
     * on: from narrow to 360, all round.
     */
    fun arc(soundId: String, degrees: Float) {
        val running = engine ?: return
        edit(running, Command.SoundArc(soundId, degrees), gestures.named("arc:$soundId"))
    }

    /**
     * Make [sound] ambient, heard everywhere, or a point again. The engine builds it again, which
     * takes a moment, so this runs off the UI thread in turn with every other build.
     */
    fun ambient(sound: SourceDescription, ambient: Boolean) {
        val running = engine ?: return
        building.launch {
            libraryFailure = try {
                running.execute(Command.SoundAmbient(sound.id, ambient))
                null
            } catch (failure: EngineException) {
                failure.message
            }
            if (engine !== running) return@launch
            refresh(running)
        }
    }

    /**
     * Make the playing scene a nature scene or a listening session. Its weather and air stay in its file
     * either way: a listening session only stops running them, so switching back brings them back.
     */
    fun sceneKind(kind: SceneKind) {
        val running = engine ?: return
        edit(running, Command.SceneKindSet(kind), gesture = null)
        weather = running.weather()
    }

    /**
     * Mix [layer] of [sound]: [levelDb] against the layer as its generator makes it, heard alone with
     * [solo], left out with [mute]. A fader dragged is one step.
     */
    fun layer(sound: SourceDescription, layer: SoundLayer, levelDb: Float, solo: Boolean, mute: Boolean) {
        val running = engine ?: return
        edit(running, Command.LayerMix(sound.id, layer.key, levelDb, solo, mute), gestures.named("layer:${sound.id}:${layer.key}"))
    }

    /** Why the last layer placed apart or taken back did not move; null once one does. */
    var layerFailure by mutableStateOf<String?>(null)
        private set

    /**
     * Give [layer] of [sound] a place of its own, [offset] metres from the sound (x east, y north,
     * z up), move it there when it has one, or take it back to the sound with null. Placing it and
     * taking it back are a step each; moving it is one step for as long as it is dragged, and
     * the scene's description is read again by [placed] after, as a sound's move is.
     * A refusal (every layer voice in use, or a sound whose layers cannot be told apart) leaves
     * the scene as it was and says why in [layerFailure].
     */
    fun placeLayer(sound: SourceDescription, layer: SoundLayer, offset: Position?) {
        val running = engine ?: return
        val placing = layer.offset == null
        if (offset == null && placing) return
        val moving = offset != null && !placing
        val command = Command.LayerPlace(sound.id, layer.key, offset)
        layerFailure = try {
            perform(running, command, if (moving) gestures.named("layer-move:${sound.id}:${layer.key}") else null)
            null
        } catch (_: EngineException.CommandQueueFull) {
            // As any command: the next one catches up.
            null
        } catch (_: EngineException.NoFreeLayerVoice) {
            "Every one of the scene's layer voices is in use: take a placed layer back to its sound first."
        } catch (refused: EngineException.Refused) {
            if (sound.layersSeparable) refused.message else "The layers of ${sound.name} cannot be placed apart yet."
        } catch (refused: EngineException) {
            refused.message
        }
        if (layerFailure != null) return
        // Placed or taken back, it is drawn where it now is at once; a move is read back when it ends.
        refresh(running, describing = placing || offset == null)
    }

    /** Draw [layer] of [sound] in [color] (`#rrggbb`), or in its default colour (its sound's turned to a hue of its own) with null. Nothing heard changes. */
    fun colorLayer(sound: SourceDescription, layer: SoundLayer, color: String?) {
        val running = engine ?: return
        edit(running, Command.LayerColor(sound.id, layer.key, color), gesture = null)
    }

    /** Why the last change of place did not work; null once one does. */
    var placeFailure by mutableStateOf<String?>(null)
        private set

    /**
     * Play the scene in [space], an environment file, or with null in the dry space; it is saved with the
     * scene and undone like any edit. The engine builds the scene again there with every sound as it is,
     * which takes a moment and leaves a short gap in the sound, so this runs off the UI thread.
     */
    fun place(space: String?) {
        val running = engine ?: return
        if (description?.space == space) return
        building.launch {
            placeFailure = try {
                running.execute(Command.ScenePlace(space))
                null
            } catch (failure: EngineException) {
                failure.message
            }
            if (engine !== running) return@launch
            refresh(running)
            outputs = running.outputs()
        }
    }

    /** Give the place air at [temperature] °C and [humidity] % relative humidity; it is saved with the scene. */
    fun atmosphere(temperature: Float, humidity: Float) {
        val running = engine ?: return
        edit(running, Command.SceneAtmosphere(temperature, humidity), gestures.named("air"))
    }

    /**
     * How loud the scene's direct sound is over the ground between [from] and [to], on [columns]
     * by [rows] points: every sound that is heard, or [only] the one with that id. Null with
     * nothing playing, or when the sound is gone from the scene.
     */
    fun loudness(from: Position, to: Position, columns: Int, rows: Int, only: String?): LoudnessMap? =
        try {
            engine?.loudness(from, to, columns.toUInt(), rows.toUInt(), only)
        } catch (_: EngineException.Refused) {
            null
        }

    /**
     * Take [sounds] out of the playing scene, as one step. Each is also dropped from what is heard
     * alone first, so that removing a layer that was heard alone lets the others sound again.
     */
    fun remove(sounds: List<SourceDescription>) {
        val running = engine ?: return
        if (sounds.isEmpty()) return
        val gesture = gestures.batch("remove")
        sounds.forEach { sound ->
            forgetHearingAlone(sound.id)
            edit(running, Command.SoundRemove(sound.id), gesture, describing = false)
        }
        description = running.scene()
    }

    /**
     * Write the playing scene to [path] under [title]. From then on the scene that plays is that
     * file, without restarting it, so the next save goes there too.
     */
    fun save(path: String, title: String) {
        val running = engine ?: return
        val playing = request ?: return
        try {
            running.execute(Command.SceneSave(path, title))
        } catch (refused: EngineException) {
            saveFailure = refused.message
            return
        }
        saveFailure = null
        unsaved = running.unsaved()
        saves++
        val directory = path.substringBeforeLast('/', ".")
        val written = runCatching { listScenes(directory) }.getOrNull()?.firstOrNull { it.path == path }
        if (written != null) request = playing.copy(scene = written, new = null)
    }

    /** The steps that can be undone and redone in the playing scene, named by the engine; null with nothing playing. */
    var history by mutableStateOf<EditHistory?>(null)
        internal set

    /** Take the scene back one step. */
    fun undo() = travel(-1)

    /** Take again the last step undone. */
    fun redo() = travel(1)

    /** Take the scene to entry [index] of its history line, 0 being as it was opened. */
    fun travelTo(index: Int) {
        val at = history?.undoable?.size ?: return
        travel(index - at)
    }

    /**
     * Go [steps] back (negative) or forward. Bringing a sound back builds it again, so this runs
     * off the UI thread, in turn with every other build. The engine keeps what the listener
     * silenced through it.
     */
    private fun travel(by: Int) {
        val running = engine ?: return
        if (by == 0) return
        building.launch {
            val travel = if (by < 0) Command.EditUndo(Document.SCENE) else Command.EditRedo(Document.SCENE)
            for (step in 1..kotlin.math.abs(by)) {
                // Past the end of the steps is not a failure: there is nothing more to go to.
                if (!running.check(travel).enabled) break
                val moved = try {
                    running.execute(travel).changed
                } catch (refused: EngineException) {
                    refusal = refused.message
                    false
                }
                if (!moved) break
            }
            if (engine !== running) return@launch
            refresh(running)
            weather = running.weather()
            // A step that changed the place built the scene again, on the device as it is now.
            outputs = running.outputs()
        }
    }

    /**
     * Take over what the engine says now: its steps, whether the scene is unsaved, its weather and what it
     * holds. The panels do this after their own edits; this is for an edit made another way (a program
     * driving the engine over the control channel), which the panels would not otherwise see. It waits
     * while the hand is dragging something, as the description stands still then on purpose.
     */
    fun syncWithEngine() {
        val running = engine ?: return
        if (gestures.isOpen) return
        // Only a change is taken over, so what depends on the description (the checks of the controls)
        // is worked out again when the scene changed and not four times a second.
        history = running.history(Document.SCENE).takeIf { it != history } ?: history
        unsaved = running.unsaved()
        description = running.scene().takeIf { it != description } ?: description
        weather = running.weather()
    }

    /** A drag has ended: take over where the engine now says the scene's sounds were placed. */
    fun placed() {
        description = engine?.scene() ?: return
    }

    /** A new scene starts with nothing heard alone. */
    internal fun forgetHearingAlone() {
        hearingAlone = null
    }

    /** [soundId] is taken out of the scene: nothing waits for it to be heard alone or given back. */
    private fun forgetHearingAlone(soundId: String) {
        val held = hearingAlone ?: return
        val ids = held.ids - soundId
        if (ids.isEmpty()) hearAlone(emptySet()) else hearingAlone = held.copy(ids = ids, mutedBefore = held.mutedBefore - soundId)
    }

    /** Play on [output] from now on: the scene that plays, and every scene started after it. */
    fun chooseOutput(output: Output) {
        chosenOutput = output
        store.write(OutputKey, output.saved())
        tell(Command.OutputSelect(output))
    }

    /** Switch a scene that just started to the chosen output, when it can be played here. */
    internal fun followChosenOutput() {
        val chosen = chosenOutput?.takeIf { it in outputs } ?: return
        tell(Command.OutputSelect(chosen))
    }

    /** Let [tracker] turn the listener with the head, or switch it off with null. */
    fun chooseHeadTracker(tracker: HeadTracker?) {
        headTracker = tracker
        engine?.let(::followHeadTracker)
    }

    /** Give [running] the chosen tracker. A failure is kept for Settings to show. */
    internal fun followHeadTracker(running: Engine) {
        headTrackingFailure = try {
            running.execute(Command.ListenerHeadTracker(headTracker))
            null
        } catch (refused: EngineException.HeadTracking) {
            refused.message
        }
    }

    /**
     * How loud this device plays digital full scale, in dB SPL where you sit with the computer's volume at its
     * top, or null for none. The engine raises the scene by its full scale less this, so its calibrated levels
     * are heard at their level. It belongs to this device and not to a scene, so it outlives a scene and a
     * restart, as [chosenOutput] does.
     */
    var calibration by mutableStateOf(store.read(CalibrationKey)?.toFloatOrNull())
        private set

    /** The AirPlay and Google Cast receivers on the network, found when Settings asks; no scene needs to play. */
    val receivers = atrium.app.player.ReceiverSearch()

    /** The receiver the playing scene was sent to, with the engine it was sent from: a new scene plays here again. */
    private var sentTo by mutableStateOf<Pair<Engine, String>?>(null)

    /** The address of the receiver the scene plays on, or null when it plays on this device. */
    val playingOn: String? get() = sentTo?.takeIf { it.first === engine }?.second

    /** The receiver being switched to, or "" for this device, while the switch is under way. */
    var switchingTo by mutableStateOf<String?>(null)
        private set

    /** Why the last switch of receiver failed; null when it did not. */
    var receiverFailure by mutableStateOf<String?>(null)
        private set

    /**
     * Play the scene on the receiver at [address] (as the receiver list gives it) instead of this device, or
     * with null here again. The engine pairs with the receiver and builds the scene again in stereo, which
     * takes a moment, so this runs off the UI thread. The receiver's own volume is left as it is.
     */
    fun playOn(address: String?) {
        val running = engine ?: return
        if (address == playingOn || switchingTo != null) return
        switchingTo = address ?: ""
        building.launch {
            receiverFailure = try {
                running.execute(Command.OutputReceiver(address))
                sentTo = address?.let { running to it }
                null
            } catch (failure: EngineException) {
                failure.message
            }
            switchingTo = null
            if (engine !== running) return@launch
            refresh(running)
            outputs = running.outputs()
            followCalibration()
        }
    }

    /** Say this device plays full scale at [fullScaleDbSpl] dB SPL, or with null take the calibration away. */
    fun chooseCalibration(fullScaleDbSpl: Float?) {
        calibration = fullScaleDbSpl
        store.write(CalibrationKey, fullScaleDbSpl?.toString() ?: "")
        tell(Command.OutputCalibration(fullScaleDbSpl))
    }

    /** Give a scene that just started the device's calibration: its full scale is its own, so the gain is worked out again. */
    internal fun followCalibration() {
        calibration?.let { tell(Command.OutputCalibration(it)) }
    }

    /** Set the master volume, 0 to 1. It is the listener's own, like a mute: not saved, not undone. */
    fun setVolume(volume: Float) = tell(Command.OutputVolume(volume))

    /**
     * Do [command], which is never a step of the scene (pausing, a mute, the volume, the output): nothing
     * to read back. A command dropped because the audio thread is behind is not an error, the next one
     * catches up; any other refusal is kept in [refusal].
     */
    private fun tell(command: Command) {
        val running = engine ?: return
        try {
            running.execute(command)
        } catch (_: EngineException.CommandQueueFull) {
        } catch (refused: EngineException) {
            refusal = refused.message
        }
    }

    /**
     * Do [command] as a step of the scene, one with the others of [gesture] when it has a name (the
     * engine joins them by it), and take over what the engine now says: the steps that can be undone,
     * whether the scene is unsaved and, with [describing], its description. Null when the command did
     * not happen: dropped because the audio thread is behind, or refused, and then [refusal] says why.
     */
    private fun edit(running: Engine, command: Command, gesture: String?, describing: Boolean = true): Outcome? {
        val outcome = try {
            perform(running, command, gesture)
        } catch (_: EngineException.CommandQueueFull) {
            return null
        } catch (refused: EngineException) {
            refusal = refused.message
            return null
        }
        refusal = null
        refresh(running, describing)
        return outcome
    }

    private fun perform(running: Engine, command: Command, gesture: String?): Outcome =
        if (gesture == null) running.execute(command) else running.executeMerged(command, gesture)

    /** Take over what [running] says about the scene after a change: its steps, whether it is unsaved and, with [describing], what it holds. */
    private fun refresh(running: Engine, describing: Boolean = true) {
        history = running.history(Document.SCENE)
        unsaved = running.unsaved()
        if (describing) description = running.scene()
    }
}

/** What the held S key is doing: the sounds heard [ids] alone, and the ones that were [mutedBefore] it began. */
private data class HearingAlone(val ids: Set<String>, val mutedBefore: Set<String>)

/** A rest asked for while a handle is dragged, with the gesture it belongs to. */
private data class WantedGap(val soundId: String, val shortest: Float, val longest: Float, val gesture: String?)

/** The scene asked for, and when it is a new one with no file yet, what to start it as. */
internal data class PlayRequest(val scene: SceneFile, val number: Int, val new: NewScene? = null)

/** An empty scene to start, of [kind]: the engine decides where it starts. */
internal data class NewScene(val kind: SceneKind)

/** How many sounds the engine can play at once. */
internal const val VoiceCount = 16

/** How long building a take to hear it may take before it is heard (it decodes a recording). */
private val BuildingTakes = 1.5.seconds

/** Where the presets are, relative to the working directory, like the scenes. */
internal const val PresetDirectory = "sources"

/** Where the environments a scene can play in are, relative to the working directory, like the scenes. */
internal const val EnvironmentDirectory = "environments"

private const val OutputKey = "output"
private const val CalibrationKey = "calibration"
