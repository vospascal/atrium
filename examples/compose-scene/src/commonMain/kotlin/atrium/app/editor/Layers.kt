package atrium.app.editor

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

import atrium.app.ui.AtriumSpace

import atrium.app.ui.AtriumSize

import atrium.app.ui.AtriumShape

import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import atrium.engine.SoundLayer
import atrium.engine.SourceDescription
import atrium.engine.SourceSignal
import atrium.app.ink.LocalInkTint
import atrium.app.ui.PaperText
import atrium.app.ui.Hint
import atrium.app.ui.hinted
import atrium.app.ui.node
import atrium.app.session.Session
import atrium.app.session.outlineOf
import atrium.app.ui.listRow
import atrium.app.ink.parseColor
import kotlin.time.TimeMark
import kotlin.time.TimeSource

/**
 * How the Layers panel shows one scene's tree, kept by [Workspace.layersOf]: which folders are
 * [folded] (by [LayerFolder.key]), which sounds show their layers ([openSounds], by id), the
 * folders [made] here that may hold nothing yet, the folder last [clicked] (where New folder
 * goes, see [newFolderParent]) and the one whose name is being typed ([renaming]).
 */
@Stable
internal class LayerTreeState {
    var folded by mutableStateOf(emptySet<String>())
        private set
    var openSounds by mutableStateOf(emptySet<String>())
        private set
    var made by mutableStateOf(emptyList<List<String>>())
        private set
    var clicked by mutableStateOf<List<String>?>(null)
    var renaming by mutableStateOf<List<String>?>(null)

    fun toggleFolded(key: String) {
        folded = if (key in folded) folded - key else folded + key
    }

    fun toggleOpen(id: String) {
        openSounds = if (id in openSounds) openSounds - id else openSounds + id
    }

    /** Make an empty folder at [path], open the folders around it, and start typing its name. */
    fun make(path: List<String>) {
        made = made + listOf(path)
        folded = folded - (1 until path.size).map { path.take(it).joinToString("/") }.toSet()
        renaming = path
    }

    /** After [move]: what was folded, made or last clicked goes with its folder. */
    fun moved(move: FolderMove) {
        made = movedFolders(made, move)
        folded = folded.mapNotNull { key ->
            if (key.isEmpty()) return@mapNotNull key
            val path = folderPath(key)
            (move.applyTo(path) ?: path).takeIf { it.isNotEmpty() }?.joinToString("/")
        }.toSet()
        clicked = clicked?.let { move.applyTo(it) ?: it }?.takeIf { it.isNotEmpty() }
        renaming = null
    }
}

/**
 * Make a folder with New folder: inside the folder last clicked while its sounds are what is
 * selected, otherwise at the top. It holds nothing until a sound is dragged into it, so it lives
 * only in the app until then; its name is ready to be typed.
 */
internal fun makeFolder(state: LayerTreeState, sounds: List<SourceDescription>, selection: Selection) {
    val tree = layerTree(sounds, { it.group }, state.made)
    state.make(newFolderPath(tree, newFolderParent(tree, state.clicked, selection) { it.id }))
}

/**
 * Each of a sound's [count] layers as its meter in the Layers panel shows it, 0 to 1, on the
 * scale of the layer's sub-lane in the tracks: nothing while the sound is [silent] (paused,
 * silenced or resting between takes), and nothing for a layer [signal] does not report.
 */
internal fun layerMeters(count: Int, signal: SourceSignal?, silent: Boolean): List<Float> =
    List(count) { index -> if (silent) 0f else signal?.layerRms?.getOrNull(index)?.let(::outlineOf) ?: 0f }

/**
 * The sounds of the playing scene as layers, in their folders (see [layerTree]). The ear in
 * front of a layer silences it and brings it back, the way the eye in a layer list hides a
 * layer; a folder's ear does it for everything under it. A click selects a layer, and with
 * Shift or ⌘ held adds it to the others; a click on a folder's name selects everything under it.
 * A click on one of a sound's own layers selects that layer alone (see [Selection]).
 * Folders fold with the triangle, and a sound with layers of its own unfolds to them. A row
 * dragged onto a folder moves it there, and a folder's heading dragged onto another moves the
 * folder; a double click on a folder's name renames it.
 *
 * [strengths] is how strongly each sound reaches the listener right now, from 0 to 1, in the
 * order the scene lists its sounds. [onTyping] tells the editor while a folder's name is typed,
 * so a space typed there stays a space.
 */
@Composable
internal fun Layers(
    session: Session,
    strengths: List<Float>,
    selection: Selection,
    onSelection: (Selection) -> Unit,
    state: LayerTreeState,
    onTyping: (Boolean) -> Unit,
) {
    val sounds = session.description?.sources.orEmpty()
    val voices = session.telemetry?.sources.orEmpty()
    val meters = sounds.associate { sound ->
        val voice = voices.firstOrNull { it.sound == sound.id }
        // As the sound's own meter: nothing while paused, silenced or resting between takes.
        val silent = session.paused || sound.muted || voice?.take == null
        sound.id to layerMeters(sound.layers.size, voice?.signal, silent)
    }
    LayerTreeList(
        sounds, strengths, meters, selection, state,
        onSelection = onSelection,
        onMute = session::toggleMute,
        onLayerMute = { sound, layer -> session.layer(sound, layer, layer.levelDb, layer.solo, !layer.mute) },
        onRegroup = session::regroup,
        onTyping = onTyping,
    )
}

/**
 * The tree of [Layers] from what it shows: [layerLevels] are each sound's [layerMeters] by its
 * id. Every change goes out through the callbacks; [onRegroup] gets the new groups a drag or a
 * rename gives, to be made as one step.
 */
@Composable
internal fun LayerTreeList(
    sounds: List<SourceDescription>,
    strengths: List<Float>,
    layerLevels: Map<String, List<Float>>,
    selection: Selection,
    state: LayerTreeState,
    onSelection: (Selection) -> Unit,
    onMute: (List<SourceDescription>) -> Unit,
    onLayerMute: (SourceDescription, SoundLayer) -> Unit,
    onRegroup: (changes: List<Pair<SourceDescription, String?>>) -> Unit,
    onTyping: (Boolean) -> Unit,
) {
    val keys = remember { HeldKeys() }
    val carry = remember { Carry<LayerDrag>() }
    val tree = layerTree(sounds, { it.group }, state.made)
    val lines = layerLines(tree, state.folded, state.openSounds, { it.id }, { it.layers.size })
    val strengthOf = sounds.withIndex().associate { (index, sound) -> sound.id to strengths.getOrElse(index) { 0f } }
    // Where each line lies in the window, by its place in [lines], so a drag can say where it would land.
    val placed = remember { mutableStateMapOf<Int, Rect>() }
    val doubleClick = LocalViewConfiguration.current.doubleTapTimeoutMillis
    var lastClick by remember { mutableStateOf<Pair<List<String>, TimeMark>?>(null) }

    fun drop(dragged: LayerDrag, over: LayerFolder<SourceDescription>) {
        when (dragged) {
            is LayerDrag.Sounds -> onRegroup(droppedInto(sounds.filter { it.id in dragged.ids }, { it.group }, over.path))
            is LayerDrag.Folder -> {
                val move = folderDropped(dragged.path, over.path) ?: return
                onRegroup(regrouped(sounds, { it.group }, move))
                state.moved(move)
            }
        }
    }

    fun rename(folder: LayerFolder<SourceDescription>, name: String) {
        state.renaming = null
        val move = folderRenamed(folder.path, name) ?: return
        onRegroup(regrouped(sounds, { it.group }, move))
        state.moved(move)
    }

    fun clickFolder(folder: LayerFolder<SourceDescription>, held: List<String>) {
        val previous = lastClick
        val again = previous != null && previous.first == folder.path && previous.second.elapsedNow().inWholeMilliseconds < doubleClick
        lastClick = folder.path to TimeSource.Monotonic.markNow()
        // The first click of a double click has selected the folder already; the second names it.
        if (again && !keys.adding && !folder.other) {
            state.renaming = folder.path
            lastClick = null
            return
        }
        onSelection(selection.clickedFolder(held, keys.adding))
        state.clicked = if (folder.other) null else folder.path
    }

    // In the narrowest panel the meters give way, so a name three folders deep still reads.
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val columns = if (maxWidth < NarrowPanel) NarrowColumns else WideColumns
        Column(Modifier.fillMaxWidth()) {
            var row = 0
            lines.forEachIndexed { index, line ->
                val target = Modifier
                    .onGloballyPositioned { placed[index] = it.boundsInRoot() }
                    .carryTarget(carry) { dragged, _ -> drop(dragged, line.dropInto) }
                when (line) {
                    is FolderLine -> {
                        val folder = line.folder
                        val held = folder.sounds.map { it.id }
                        val renaming = !folder.other && state.renaming == folder.path
                        if (line.depth == 0) Spacer(Modifier.height(8.dp))
                        FolderHeading(
                            line,
                            columns,
                            hearing = folder.sounds.isEmpty() || !folder.sounds.all { it.muted },
                            selected = selection.holdsAll(held) || (held.isEmpty() && selection.ids.isEmpty() && state.clicked == folder.path),
                            renaming = renaming,
                            onEar = { onMute(folder.sounds) },
                            onFold = { state.toggleFolded(folder.key) },
                            onClick = { clickFolder(folder, held) },
                            onRename = { rename(folder, it) },
                            onStopRenaming = { state.renaming = null },
                            onTyping = onTyping,
                            modifier = keys.watch.then(target)
                                .then(if (folder.other || renaming) Modifier else Modifier.carrySource(carry, LayerDrag.Folder(folder.path))),
                        )
                    }
                    is SoundLine -> {
                        val sound = line.sound
                        val carried = selection.grabbed(sound.id).ids.filter { it != ListenerId }
                        SoundRow(
                            row++,
                            line,
                            columns,
                            strength = if (sound.muted) 0f else strengthOf[sound.id] ?: 0f,
                            hearing = !sound.muted,
                            selected = sound.id in selection,
                            onEar = { onMute(listOf(sound)) },
                            onFold = { state.toggleOpen(sound.id) },
                            onSelect = { onSelection(selection.clickedInList(sound.id, keys.adding)) },
                            modifier = keys.watch.then(target)
                                .carrySource(carry, LayerDrag.Sounds(carried, if (carried.size == 1) sound.name else "${carried.size} sounds")),
                        )
                    }
                    is SoundLayerLine -> {
                        val layer = line.sound.layers[line.index]
                        val id = layerId(line.sound.id, layer.key)
                        LayerOfSoundRow(
                            row++,
                            line.depth,
                            columns,
                            line.sound.id,
                            line.sound.name,
                            layer,
                            level = layerLevels[line.sound.id]?.getOrNull(line.index) ?: 0f,
                            selected = id in selection,
                            onEar = { onLayerMute(line.sound, layer) },
                            onSelect = { onSelection(selection.clickedInList(id, keys.adding)) },
                            modifier = keys.watch.then(target),
                        )
                    }
                    is EmptyFolderLine -> PaperText(
                        "Empty. Drag a sound here to keep it: a folder with no sounds is not saved.",
                        AtriumType.Label,
                        AtriumTokens.current.textMuted,
                        modifier = target.fillMaxWidth().padding(start = RowStart + AtriumSize.Ear + EarGap + columns.indent * line.depth + FoldBox + 4.dp, end = AtriumSpace.PanelEdge, top = 2.dp, bottom = 4.dp),
                    )
                }
            }
            // While something is dragged, a strip under the tree takes it out of every folder.
            if (carry.item != null) {
                Box(
                    Modifier.fillMaxWidth()
                        .onGloballyPositioned { placed[TopLevelStrip] = it.boundsInRoot() }
                        .carryTarget(carry) { dragged, _ -> drop(dragged, tree) }
                        .padding(start = 12.dp, end = AtriumSpace.PanelEdge, top = 10.dp, bottom = 4.dp)
                        .border(1.dp, AtriumTokens.current.divider, RoundedCornerShape(AtriumShape.Control))
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                ) {
                    PaperText("Top level, in no folder", AtriumType.Label, AtriumTokens.current.textMuted, singleLine = true)
                }
            }
            CarryGhost(carry) { dragged, _ ->
                val over = placed.entries
                    .firstOrNull { (index, bounds) -> (index == TopLevelStrip || index < lines.size) && bounds.contains(carry.at) }
                    ?.let { (index, _) -> if (index == TopLevelStrip) tree else lines[index].dropInto }
                val acts = over != null && (dragged !is LayerDrag.Folder || folderDropped(dragged.path, over.path) != null)
                Box(Modifier.background(if (acts) AtriumTokens.current.controlFill else AtriumTokens.current.surface, RoundedCornerShape(AtriumShape.Control)).padding(horizontal = 10.dp, vertical = 5.dp)) {
                    PaperText(dropLabel(dragged, over), AtriumType.Body, if (acts) AtriumTokens.current.onControlFill else AtriumTokens.current.text, FontWeight.SemiBold, singleLine = true)
                }
            }
        }
    }
}

/**
 * A folder's heading: its ear, the triangle that folds it, and its name, a top folder's in
 * small capitals as the groups were headed and a folder inside another in plain words; folded,
 * how many sounds it holds. While [renaming], the name is typed in place: Return or leaving
 * keeps it, Escape does not, and a name that cannot be a folder's says why under it.
 */
@Composable
private fun FolderHeading(
    line: FolderLine<SourceDescription>,
    columns: TreeColumns,
    hearing: Boolean,
    selected: Boolean,
    renaming: Boolean,
    onEar: () -> Unit,
    onFold: () -> Unit,
    onClick: () -> Unit,
    onRename: (String) -> Unit,
    onStopRenaming: () -> Unit,
    onTyping: (Boolean) -> Unit,
    modifier: Modifier,
) {
    val folder = line.folder
    val top = line.depth == 0
    var refusal by remember(renaming) { mutableStateOf<String?>(null) }
    // "Rain folder", so a folder is told from a sound of the same name.
    val label = "${folder.name} folder"
    val slug = folder.key.ifEmpty { "other" }
    Row(
        modifier.fillMaxWidth()
            .listRow(0, selected)
            .clickable(role = Role.Button, onClick = onClick)
            .node(id = "layers.folder.$slug", name = label, kind = "row", selected = selected, muted = !hearing)
            .padding(start = RowStart, end = AtriumSpace.PanelEdge, top = 2.dp, bottom = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Ear(hearing, AtriumTokens.current.textMuted, id = "layers.ear.folder.$slug", name = "Mute $label", size = AtriumSize.Ear, onClick = onEar)
        Spacer(Modifier.width(EarGap + columns.indent * line.depth))
        FoldButton(open = !line.folded, id = "layers.fold.folder.$slug", name = "Fold $label", onClick = onFold)
        Spacer(Modifier.width(4.dp))
        if (renaming) {
            FolderNameField(
                folder.name,
                onKeep = { name, leaving ->
                    val refused = folderNameRefusal(folder.path, name)
                    when {
                        refused == null -> onRename(name)
                        leaving -> onStopRenaming()
                        else -> refusal = refused
                    }
                    refused == null || leaving
                },
                onCancel = onStopRenaming,
                onTyping = onTyping,
                modifier = Modifier.weight(1f),
            )
        } else if (top) {
            PaperText(folder.name.uppercase(), AtriumType.Annotation, AtriumTokens.current.textMuted, FontWeight.SemiBold, spacing = 1.5f, singleLine = true, modifier = Modifier.weight(1f))
        } else {
            PaperText(folder.name, AtriumType.Caption, AtriumTokens.current.text, FontWeight.SemiBold, singleLine = true, modifier = Modifier.weight(1f))
        }
        if (line.folded) {
            Spacer(Modifier.width(8.dp))
            PaperText(folder.sounds.size.toString(), AtriumType.Annotation, AtriumTokens.current.textMuted)
        }
    }
    refusal?.let { reason ->
        PaperText(
            reason,
            AtriumType.Label,
            AtriumTokens.current.textMuted,
            modifier = Modifier.fillMaxWidth().padding(start = RowStart + AtriumSize.Ear + EarGap + columns.indent * line.depth + FoldBox + 4.dp, end = AtriumSpace.PanelEdge, bottom = 2.dp),
        )
    }
}

/**
 * A folder's name typed in place, all of it selected at first. [onKeep] gets it on Return, or
 * with leaving when the field is left, and says whether that ended the typing.
 */
@Composable
private fun FolderNameField(
    name: String,
    onKeep: (name: String, leaving: Boolean) -> Boolean,
    onCancel: () -> Unit,
    onTyping: (Boolean) -> Unit,
    modifier: Modifier,
) {
    var text by remember { mutableStateOf(TextFieldValue(name, TextRange(0, name.length))) }
    val focus = remember { FocusRequester() }
    var focused by remember { mutableStateOf(false) }
    var done by remember { mutableStateOf(false) }
    val typing by rememberUpdatedState(onTyping)
    LaunchedEffect(Unit) { focus.requestFocus() }
    // Leaving the panel while typing must not leave the editor's keys switched off.
    DisposableEffect(Unit) { onDispose { typing(false) } }
    BasicTextField(
        text,
        onValueChange = { text = it },
        singleLine = true,
        textStyle = TextStyle(color = AtriumTokens.current.text, fontSize = AtriumType.Caption, fontWeight = FontWeight.SemiBold),
        cursorBrush = SolidColor(AtriumTokens.current.text),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = {
            // Kept now: the field going away after must not keep it a second time.
            done = onKeep(text.text, false)
        }),
        modifier = modifier
            .focusRequester(focus)
            .onFocusChanged {
                if (focused && !it.isFocused && !done) {
                    done = true
                    onKeep(text.text, true)
                }
                focused = it.isFocused
                typing(it.isFocused)
            }
            .onPreviewKeyEvent { event ->
                if (event.type != KeyEventType.KeyDown || event.key != Key.Escape) return@onPreviewKeyEvent false
                done = true
                onCancel()
                true
            },
    )
}

/** A sound's row: its ear, the triangle that unfolds its layers when it has any, its colour, its name and how strongly it is heard. */
@Composable
private fun SoundRow(
    row: Int,
    line: SoundLine<SourceDescription>,
    columns: TreeColumns,
    strength: Float,
    hearing: Boolean,
    selected: Boolean,
    onEar: () -> Unit,
    onFold: () -> Unit,
    onSelect: () -> Unit,
    modifier: Modifier,
) {
    val sound = line.sound
    val ink = LocalInkTint.current ?: parseColor(sound.color)
    Row(
        modifier.fillMaxWidth()
            .listRow(row, selected)
            .clickable(role = Role.Button, onClick = onSelect)
            .node(id = "layers.row.${sound.id}", name = sound.name, kind = "row", selected = selected, muted = !hearing)
            .padding(start = RowStart, end = AtriumSpace.PanelEdge, top = 2.dp, bottom = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Ear(hearing, AtriumTokens.current.text, id = "layers.ear.${sound.id}", name = "Mute ${sound.name}", size = AtriumSize.Ear, onClick = onEar)
        Spacer(Modifier.width(EarGap + columns.indent * line.depth))
        val open = line.open
        if (open != null) FoldButton(open, id = "layers.fold.${sound.id}", name = "Fold ${sound.name}", onClick = onFold) else Spacer(Modifier.width(FoldBox))
        Spacer(Modifier.width(4.dp))
        Canvas(Modifier.size(8.dp)) { drawCircle(ink.copy(alpha = if (hearing) 1f else .35f)) }
        Spacer(Modifier.width(8.dp))
        PaperText(sound.name, AtriumType.BodyLarge, if (hearing) AtriumTokens.current.text else AtriumTokens.current.textMuted, singleLine = true, modifier = Modifier.weight(1f))
        Spacer(Modifier.width(8.dp))
        Meter(strength, Modifier.width(columns.meter).height(10.dp))
    }
}

/**
 * One layer of a sound, under it: its ear (the layer's mute, as M in the inspector), its colour
 * where its sound's stands, its name, a mark when it has a place of its own, and its own level.
 * A click selects it alone.
 */
@Composable
private fun LayerOfSoundRow(
    row: Int,
    depth: Int,
    columns: TreeColumns,
    soundId: String,
    soundName: String,
    layer: SoundLayer,
    level: Float,
    selected: Boolean,
    onEar: () -> Unit,
    onSelect: () -> Unit,
    modifier: Modifier,
) {
    val hearing = !layer.mute
    val ink = LocalInkTint.current ?: parseColor(layer.color)
    // "hiss of Rain on leaves": the layer's name first, and which sound's it is, since two sounds can both have a hiss.
    val label = "${layer.name} of $soundName"
    val id = layerId(soundId, layer.key)
    Row(
        modifier.fillMaxWidth()
            .listRow(row, selected)
            .clickable(role = Role.Button, onClick = onSelect)
            .node(id = "layers.row.$id", name = label, kind = "row", selected = selected, muted = !hearing)
            .padding(start = RowStart, end = AtriumSpace.PanelEdge, top = 1.dp, bottom = 1.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Ear(hearing, AtriumTokens.current.text, id = "layers.ear.$id", name = "Mute $label", size = AtriumSize.Ear, onClick = onEar)
        Spacer(Modifier.width(EarGap + columns.indent * depth + FoldBox + 4.dp))
        Canvas(Modifier.size(8.dp)) { drawCircle(ink.copy(alpha = if (hearing) 1f else .35f)) }
        Spacer(Modifier.width(8.dp))
        Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
            PaperText(layer.name, AtriumType.Caption, if (hearing) AtriumTokens.current.text else AtriumTokens.current.textMuted, singleLine = true, modifier = Modifier.weight(1f, fill = false))
            if (layer.offset != null) {
                Spacer(Modifier.width(6.dp))
                PlacedMark(AtriumTokens.current.textMuted)
            }
        }
        Spacer(Modifier.width(8.dp))
        Meter(if (hearing || layer.solo) level else 0f, Modifier.width(columns.meter * .7f).height(8.dp))
    }
}

/**
 * The mark of a layer with a place of its own: a small dot joined by a line to a ring, as the
 * map draws a placed layer joined to its sound.
 */
@Composable
private fun PlacedMark(color: Color) {
    Canvas(Modifier.size(12.dp)) {
        val stroke = 1.2.dp.toPx()
        val from = Offset(size.width * .2f, size.height * .8f)
        val to = Offset(size.width * .72f, size.height * .28f)
        drawLine(color, from, to, stroke, StrokeCap.Round)
        drawCircle(color, 1.6.dp.toPx(), from)
        drawCircle(color, 2.4.dp.toPx(), to, style = Stroke(stroke))
    }
}

/** The triangle that folds a folder, or a sound's layers, with room around it to be hit. */
@Composable
private fun FoldButton(open: Boolean, id: String, name: String, onClick: () -> Unit) {
    Box(
        Modifier.size(FoldBox).clickable(role = Role.Button, onClickLabel = if (open) "Fold" else "Open", onClick = onClick)
            .node(id = id, name = name)
            .semantics { stateDescription = if (open) "Open" else "Folded" },
        contentAlignment = Alignment.Center,
    ) { FoldMark(open) }
}

/** Where a row starts, the gap after its ear, and the triangle's place. */
private val RowStart = 12.dp
private val EarGap = 4.dp
private val FoldBox = 14.dp

/** How far each level of folders steps in, and how long a sound's meter is; a layer's is seven tenths of it. */
private data class TreeColumns(val indent: Dp, val meter: Dp)

private val WideColumns = TreeColumns(indent = 12.dp, meter = 56.dp)

/** Below [NarrowPanel] the levels step in less and the meters are shorter, so a name three folders deep still reads. */
private val NarrowColumns = TreeColumns(indent = 8.dp, meter = 28.dp)
private val NarrowPanel = 260.dp

/** Where [LayerTreeList] keeps the strip under the tree among its lines' places. */
private const val TopLevelStrip = -1

/**
 * The bar under the layers, where a layer list keeps its actions: make a new
 * folder, add a sound from the library, duplicate the selected layers, play the
 * selected loops in step when [onPlayInStep] is given (two or more of them
 * loop), and delete them. When the selection cannot be duplicated, [duplicateRefusal] is the engine's
 * reason (every voice in use, say), which Duplicate shows.
 */
@Composable
internal fun LayerActions(
    canChange: Boolean,
    duplicateRefusal: String?,
    onNewFolder: () -> Unit,
    onAdd: () -> Unit,
    onDuplicate: () -> Unit,
    onPlayInStep: (() -> Unit)?,
    onDelete: () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = AtriumSpace.PanelEdge, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Spacer(Modifier.weight(1f))
        ActionIcon("New folder", onClick = onNewFolder) { color -> newFolder(color) }
        Spacer(Modifier.width(6.dp))
        ActionIcon("Add sound", onClick = onAdd) { color -> plus(color) }
        Spacer(Modifier.width(6.dp))
        ActionIcon("Duplicate", enabled = canChange && duplicateRefusal == null, hint = duplicateRefusal, onClick = onDuplicate) { color -> copies(color) }
        Spacer(Modifier.width(6.dp))
        ActionIcon("Play in step", enabled = onPlayInStep != null, onClick = { onPlayInStep?.invoke() }) { color -> inStep(color) }
        Spacer(Modifier.width(6.dp))
        ActionIcon("Delete", enabled = canChange, onClick = onDelete) { color -> bin(color) }
    }
}

/**
 * An icon in the bar under the layers: [name] says what it does, and a disabled one is faint and does
 * nothing; [hint] says why it is disabled, where the engine has a reason.
 */
@Composable
private fun ActionIcon(name: String, enabled: Boolean = true, hint: String? = null, onClick: () -> Unit, draw: androidx.compose.ui.graphics.drawscope.DrawScope.(Color) -> Unit) {
    val color = if (enabled) AtriumTokens.current.text else AtriumTokens.current.textDisabled
    Hint(hint) {
        Canvas(Modifier.size(AtriumSize.ActionIcon).clickable(enabled = enabled, role = Role.Button, onClick = onClick).node(id = "layers.action." + name.lowercase().replace(' ', '-'), name = name).hinted(hint).padding(8.dp)) { draw(color) }
    }
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.plus(color: Color) {
    val stroke = 1.8.dp.toPx()
    drawLine(color, Offset(size.width / 2, size.height * .12f), Offset(size.width / 2, size.height * .88f), stroke, StrokeCap.Round)
    drawLine(color, Offset(size.width * .12f, size.height / 2), Offset(size.width * .88f, size.height / 2), stroke, StrokeCap.Round)
}

/** A folder with a tab on its back and a small plus on its front: a new folder. */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.newFolder(color: Color) {
    val stroke = 1.6.dp.toPx()
    val w = size.width
    val h = size.height
    val folder = Path().apply {
        moveTo(w * .06f, h * .18f)
        lineTo(w * .38f, h * .18f)
        lineTo(w * .48f, h * .30f)
        lineTo(w * .94f, h * .30f)
        lineTo(w * .94f, h * .86f)
        lineTo(w * .06f, h * .86f)
        close()
    }
    drawPath(folder, color, style = Stroke(stroke))
    drawLine(color, Offset(w * .5f, h * .45f), Offset(w * .5f, h * .73f), stroke, StrokeCap.Round)
    drawLine(color, Offset(w * .36f, h * .59f), Offset(w * .64f, h * .59f), stroke, StrokeCap.Round)
}

/** Two sheets, one over the other: a copy. */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.copies(color: Color) {
    val stroke = androidx.compose.ui.graphics.drawscope.Stroke(width = 1.6.dp.toPx())
    val corner = androidx.compose.ui.geometry.CornerRadius(AtriumShape.Mark.toPx())
    val sheet = androidx.compose.ui.geometry.Size(size.width * .62f, size.height * .62f)
    drawRoundRect(color, Offset(size.width * .08f, size.height * .08f), sheet, corner, style = stroke)
    drawRoundRect(color, Offset(size.width * .30f, size.height * .30f), sheet, corner, style = stroke)
}

/** Two tracks, one shorter than the other, under one playhead: loops in step. */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.inStep(color: Color) {
    val stroke = 1.6.dp.toPx()
    val w = size.width
    val h = size.height
    drawLine(color, Offset(w * .08f, h * .34f), Offset(w * .92f, h * .34f), stroke, StrokeCap.Round)
    drawLine(color, Offset(w * .08f, h * .66f), Offset(w * .72f, h * .66f), stroke, StrokeCap.Round)
    drawLine(color, Offset(w * .5f, h * .08f), Offset(w * .5f, h * .92f), stroke, StrokeCap.Round)
}

/** A waste bin: a lid with a handle, and a tapering body with two ribs. */
private fun androidx.compose.ui.graphics.drawscope.DrawScope.bin(color: Color) {
    val stroke = 1.6.dp.toPx()
    val w = size.width
    val h = size.height
    drawLine(color, Offset(w * .08f, h * .24f), Offset(w * .92f, h * .24f), stroke, StrokeCap.Round)
    drawLine(color, Offset(w * .38f, h * .08f), Offset(w * .62f, h * .08f), stroke, StrokeCap.Round)
    val body = Path().apply {
        moveTo(w * .2f, h * .24f)
        lineTo(w * .27f, h * .95f)
        lineTo(w * .73f, h * .95f)
        lineTo(w * .8f, h * .24f)
    }
    drawPath(body, color, style = Stroke(stroke))
    drawLine(color, Offset(w * .42f, h * .42f), Offset(w * .43f, h * .78f), stroke, StrokeCap.Round)
    drawLine(color, Offset(w * .58f, h * .42f), Offset(w * .57f, h * .78f), stroke, StrokeCap.Round)
}

/**
 * An ear: drawn whole for a layer that is heard, faint and struck through for
 * one that is silenced. Press it to change that. It is a switch called [name]
 * ("Mute Rain"), with the id [id], and it says whether what it stands for is silenced.
 */
@Composable
internal fun Ear(hearing: Boolean, color: Color, id: String, name: String, size: Dp = 26.dp, onClick: () -> Unit) {
    Canvas(
        Modifier.size(size).clickable(role = Role.Switch, onClick = onClick)
            .node(id = id, name = name, muted = !hearing)
            .semantics { toggleableState = if (hearing) ToggleableState.Off else ToggleableState.On }
            .padding(4.dp),
    ) {
        val w = this.size.width
        val h = this.size.height
        val ink = color.copy(alpha = if (hearing) 1f else .35f)
        val stroke = Stroke(1.6.dp.toPx(), cap = StrokeCap.Round)
        // The rim: up the back, over the top, down the front into the lobe.
        val rim = Path().apply {
            moveTo(w * .40f, h * .96f)
            cubicTo(w * .14f, h * .86f, w * .30f, h * .64f, w * .24f, h * .44f)
            cubicTo(w * .16f, h * .14f, w * .50f, h * .00f, w * .72f, h * .12f)
            cubicTo(w * .96f, h * .26f, w * .90f, h * .54f, w * .72f, h * .64f)
            cubicTo(w * .58f, h * .72f, w * .68f, h * .90f, w * .40f, h * .96f)
        }
        drawPath(rim, ink, style = stroke)
        // The fold inside it.
        val fold = Path().apply {
            moveTo(w * .42f, h * .46f)
            cubicTo(w * .38f, h * .26f, w * .66f, h * .22f, w * .68f, h * .40f)
        }
        drawPath(fold, ink, style = stroke)
        if (!hearing) {
            drawLine(color.copy(alpha = .7f), Offset(w * .08f, h * .92f), Offset(w * .92f, h * .08f), 1.6.dp.toPx(), StrokeCap.Round)
        }
    }
}

/** How strongly a layer reaches the listener, 0 to 1. */
@Composable
private fun Meter(strength: Float, modifier: Modifier) {
    val track = AtriumTokens.current.rail
    val fill = AtriumTokens.current.text
    Canvas(modifier) {
        val middle = size.height / 2
        drawLine(track, Offset(0f, middle), Offset(size.width, middle), strokeWidth = 3.dp.toPx())
        if (strength > 0f) {
            drawLine(fill, Offset(0f, middle), Offset(size.width * strength.coerceIn(0f, 1f), middle), strokeWidth = 3.dp.toPx())
        }
    }
}

/** The heading for sounds whose scene gives them no group. */
internal const val UngroupedLayers = "Other"

/** The quietest and loudest level a layer's slider reaches, in dB SPL at 1 m. */
internal const val QuietestLayerLevel = 20f
internal const val LoudestLayerLevel = 100f
