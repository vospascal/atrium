package atrium.app.editor

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumShape
import androidx.compose.foundation.shape.RoundedCornerShape
import atrium.app.ui.AtriumTheme
import atrium.app.ui.AtriumType

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.foundation.focusable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import atrium.engine.Availability
import atrium.engine.Command
import atrium.engine.Document
import atrium.engine.SceneFile
import atrium.app.ink.LocalInkTint
import atrium.app.ui.Look
import atrium.app.ui.PaperText
import atrium.app.ui.node
import atrium.app.ui.nodeTheme
import atrium.app.ui.panel
import atrium.app.ui.ScrollArea
import atrium.app.session.Session
import atrium.app.ui.Splitter
import atrium.app.ink.inksFor

/**
 * The editor for the playing scene, in the player's paper style. In a wide
 * window the map is in the middle, with the layers and the library on the
 * left, the inspector on the right and the tracks underneath. Each of those
 * three can be hidden and resized by dragging its border, and the layout is
 * kept between launches; Tab hides or shows them all. In a narrow window the
 * same parts are tabs. ⌘K opens the command palette over the editor: every action
 * of the editor by name, with its shortcut ([editorActions]).
 */
@Composable
internal fun Editor(open: SceneFile?, scenes: List<SceneFile>, sceneDirectory: String, session: Session, look: Look, workspace: Workspace, onBack: () -> Unit) {
    var opening by remember { mutableStateOf(false) }
    val sceneEditing = open != null && session.engine != null
    AtriumTheme(look.appearance) {
        val dark = AtriumTokens.current.dark
        Box(
            Modifier.fillMaxSize().background(AtriumTokens.current.surface).node(id = "screen.editor", kind = "screen").semantics { nodeTheme = if (dark) "dark" else "light" }.onPreviewKeyEvent { event ->
                // With a scene playing the editor's own list answers ⌘O; this is for the screens that have none.
                val command = event.isMetaPressed || event.isCtrlPressed
                if (event.type != KeyEventType.KeyDown || !Shortcuts.Open.matches(event.key, command, event.isShiftPressed) || opening || sceneEditing) return@onPreviewKeyEvent false
                opening = true
                true
            },
        ) {
            when {
                open == null -> Column(Modifier.fillMaxSize()) {
                    TopBar(null, session, null, onBack, onSave = {}, onSaveAs = {}, onOpen = { opening = true })
                    Rule()
                    StartScreen(scenes, session, sceneDirectory, Modifier.weight(1f).fillMaxWidth())
                }
                session.engine == null -> Column(Modifier.fillMaxSize()) {
                    TopBar(open, session, null, onBack, onSave = {}, onSaveAs = {}, onOpen = { opening = true })
                    Rule()
                    StartingNote(open, session, Modifier.weight(1f).fillMaxWidth())
                }
                else -> SceneEditor(open, session, look, workspace, onBack, onOpen = { opening = true })
            }
            if (opening) OpenDialog(scenes, session, open, sceneDirectory, onDone = { opening = false })
        }
    }
}

/** The editor with [scene] open and playing. */
@Composable
private fun SceneEditor(scene: SceneFile, session: Session, look: Look, workspace: Workspace, onBack: () -> Unit, onOpen: () -> Unit) {
    var picked by remember(session.engine) { mutableStateOf(Selection()) }
    var panel by remember { mutableStateOf(Panel.Layers) }
    var naming by remember { mutableStateOf(false) }
    // Whether the library's search has the keys: then Space and Tab are typed, not taken by the editor.
    var typing by remember { mutableStateOf(false) }
    // The command palette, over the editor, while ⌘K has it open.
    var palette by remember { mutableStateOf(false) }
    // A preset dragged from the library to the map.
    val carry = remember { Carry<atrium.engine.Preset>() }
    // Save writes over the editor's own file; a hand-written scene is saved as a copy, so it asks for a name.
    val save = { if (scene.savedByEditor) session.save(scene.path, scene.title) else naming = true }
    val keys = remember { FocusRequester() }
    LaunchedEffect(Unit) { keys.requestFocus() }
    AtriumTheme(look.appearance) {
        val tint = if (look.monochrome) AtriumTokens.current.monochromeInk else null
        CompositionLocalProvider(LocalInkTint provides tint) {
            // How strongly each sound is heard now: its measured signal where the engine reports one, so a
            // loop's quiet stretches and a voice resting between takes draw nothing; and nothing while paused,
            // when the last report would otherwise keep showing what sounded before the pause.
            val resting = session.telemetry?.sources.orEmpty().filter { it.take == null }.map { it.slot }.toSet()
            val strengths = inksFor(scene, session.description, session.telemetry).mapIndexed { index, ink ->
                when {
                    session.paused -> 0f
                    session.description?.sources?.getOrNull(index)?.slot in resting -> 0f
                    else -> ink.plume.signal?.strength ?: ink.plume.strength
                }
            }
            val sounds = session.description?.sources.orEmpty()
            // A sound taken out, by hand or by undo, is no longer selected.
            val selection = picked.among(sounds.map { it.id })
            val onSelection: (Selection) -> Unit = { picked = it }
            val chosen = sounds.filter { it.id in selection }
            val deleteChosen = {
                session.remove(chosen)
                picked = Selection()
            }
            // Duplicate asks the engine for each chosen sound: with every voice in use it says so.
            val duplicateRefusal = chosen.firstNotNullOfOrNull { session.can(Command.SoundDuplicate(it.id, null)).reason }
            val duplicateChosen: () -> Unit = { session.duplicate(chosen) { ids -> picked = Selection(ids) } }
            // How the Layers panel shows this scene's folders, kept while the app runs.
            val folders = workspace.layersOf(scene.path)
            val newFolder = { makeFolder(folders, sounds, selection) }
            val playInStepChosen: (() -> Unit)? = inStep(selection, sounds)?.let { step -> { session.playInStep(step.anchor, step.joining) } }
            val heardAlone = rememberUpdatedState(chosen.map { it.id }.toSet())
            // Whether the three panels stand side by side, as the layout below reads it; the actions list needs it too and sits above the box.
            var wideNow by remember { mutableStateOf(true) }
            val undo = session.can(Command.EditUndo(Document.SCENE))
            val redo = session.can(Command.EditRedo(Document.SCENE))
            val duplicate = if (chosen.isEmpty()) Availability(false, NothingSelectedReason) else Availability(duplicateRefusal == null, duplicateRefusal)
            // The one list of what the editor does: the keys below and the command palette both read it.
            val actions = editorActions(
                EditorHandlers(
                    save = save,
                    saveAs = { naming = true },
                    open = onOpen,
                    undo = session::undo,
                    redo = session::redo,
                    duplicate = duplicateChosen,
                    playPause = session::togglePause,
                    togglePanels = workspace::toggleAll,
                    toggleLeft = { workspace.leftShown = !workspace.leftShown },
                    toggleBottom = { workspace.bottomShown = !workspace.bottomShown },
                    toggleRight = { workspace.rightShown = !workspace.rightShown },
                    showBottomTab = { workspace.bottomTab = it },
                    hearWhole = { session.listenTo(WholeRender) },
                    back = onBack,
                ),
                EditorGates(undo, redo, duplicate, wideNow, workspace.bottomShown, hearingPart = session.probe != null),
            )
            val closePalette: () -> Unit = {
                palette = false
                keys.requestFocus()
            }
            BoxWithConstraints(
                Modifier.fillMaxSize().background(AtriumTokens.current.surface)
                    .focusRequester(keys)
                    .focusable()
                    // Hold S to hear the selection alone. It is taken here, after a text field has had
                    // the key, so an S typed into a name stays a letter.
                    .onKeyEvent { event ->
                        val plain = !(event.isMetaPressed || event.isCtrlPressed)
                        if (event.type != KeyEventType.KeyDown || event.key != Key.S || !plain || heardAlone.value.isEmpty() || palette) {
                            return@onKeyEvent false
                        }
                        session.hearAlone(heardAlone.value)
                        true
                    }
                    .onPreviewKeyEvent { event ->
                        // Letting go of S always ends it, wherever the keys go by then.
                        if (event.type == KeyEventType.KeyUp && event.key == Key.S) session.hearAlone(emptySet())
                        if (event.type != KeyEventType.KeyDown || naming) return@onPreviewKeyEvent false
                        val command = event.isMetaPressed || event.isCtrlPressed
                        if (Shortcuts.Palette.matches(event.key, command, event.isShiftPressed)) {
                            if (palette) closePalette() else palette = true
                            return@onPreviewKeyEvent true
                        }
                        // The palette's field has the keys while it is open: nothing else the editor does is taken.
                        if (palette) return@onPreviewKeyEvent false
                        val action = actionForKey(actions, event.key, command, event.isShiftPressed) ?: return@onPreviewKeyEvent false
                        val shortcut = action.shortcuts.first { it.matches(event.key, command, event.isShiftPressed) }
                        // A bare key is typed, not taken, while the library's search has the keys; with the
                        // Lab focused, space plays and pauses the Lab instead.
                        val typed = !shortcut.command && typing
                        val labSpace = shortcut == Shortcuts.PlayPause && session.lab.focused
                        if (typed || labSpace) return@onPreviewKeyEvent false
                        // Whether it can run now is the engine's to say, as it always was for a key: a refused undo changes nothing.
                        // The palette draws it disabled from the same answer, a frame later at worst.
                        action.run()
                        true
                    },
            ) {
                val wide = maxWidth >= WideFrom
                SideEffect { wideNow = wide }
                Column(Modifier.fillMaxSize()) {
                    TopBar(scene, session, if (wide) workspace else null, onBack, onSave = save, onSaveAs = { naming = true }, onOpen = onOpen)
                    Rule()
                    if (wide) {
                        // The map is always there, so the left panel only switches between its two lists.
                        val list = if (panel == Panel.Map) Panel.Layers else panel
                        Row(Modifier.weight(1f)) {
                            if (workspace.leftShown) {
                                Column(Modifier.width(workspace.leftWidth).fillMaxHeight().panel("panel." + list.name.lowercase())) {
                                    PanelTabs(listOf(Panel.Layers, Panel.Library, Panel.History), list) { panel = it }
                                    Rule()
                                    ScrollArea(Modifier.weight(1f)) {
                                        when (list) {
                                            Panel.Library -> Library(session, workspace, carry, onTyping = { typing = it }, onAdded = { id ->
                                                picked = Selection(setOf(id))
                                                panel = Panel.Layers
                                            })
                                            Panel.History -> HistoryPanel(session)
                                            else -> Layers(session, strengths, selection, onSelection, folders, onTyping = { typing = it })
                                        }
                                        Spacer(Modifier.height(24.dp))
                                    }
                                    if (list == Panel.Layers) {
                                        Rule()
                                        LayerActions(canChange = chosen.isNotEmpty(), duplicateRefusal = duplicateRefusal, onNewFolder = newFolder, onAdd = { panel = Panel.Library }, onDuplicate = duplicateChosen, onPlayInStep = playInStepChosen, onDelete = deleteChosen)
                                    }
                                }
                                Splitter(acrossWidth = true) { workspace.leftWidth += it }
                            }
                            Column(Modifier.weight(1f).fillMaxHeight()) {
                                EditorMap(session, strengths, selection, onSelection, carry, Modifier.weight(1f).fillMaxWidth())
                                if (workspace.bottomShown) {
                                    Splitter(acrossWidth = false) { workspace.bottomHeight -= it }
                                    BottomPanel(session, workspace, selection, onSelection, Modifier.fillMaxWidth().height(workspace.bottomHeight).panel("panel.bottom"))
                                }
                            }
                            if (workspace.rightShown) {
                                Splitter(acrossWidth = true) { workspace.rightWidth -= it }
                                ScrollArea(Modifier.width(workspace.rightWidth).fillMaxHeight().panel("panel.inspector")) {
                                    Inspector(session, scene, selection, Modifier.fillMaxWidth())
                                }
                            }
                        }
                    } else {
                        PanelTabs(Panel.entries, panel) { panel = it }
                        Rule()
                        when (panel) {
                            Panel.Layers -> {
                                Column(Modifier.weight(1f).panel("panel.layers").verticalScroll(rememberScrollState())) {
                                    Layers(session, strengths, selection, onSelection, folders, onTyping = { typing = it })
                                    Spacer(Modifier.height(24.dp))
                                }
                                Rule()
                                LayerActions(canChange = chosen.isNotEmpty(), duplicateRefusal = duplicateRefusal, onNewFolder = newFolder, onAdd = { panel = Panel.Library }, onDuplicate = duplicateChosen, onPlayInStep = playInStepChosen, onDelete = deleteChosen)
                            }
                            Panel.Library -> Column(Modifier.weight(1f).panel("panel.library").verticalScroll(rememberScrollState())) {
                                Library(session, workspace, carry, onTyping = { typing = it }, onAdded = { id ->
                                    picked = Selection(setOf(id))
                                    panel = Panel.Map
                                })
                                Spacer(Modifier.height(24.dp))
                            }
                            Panel.History -> Column(Modifier.weight(1f).panel("panel.history").verticalScroll(rememberScrollState())) {
                                HistoryPanel(session)
                            }
                            Panel.Map -> {
                                EditorMap(session, strengths, selection, onSelection, carry, Modifier.weight(1f).fillMaxWidth())
                                Rule()
                                Inspector(
                                    session, scene, selection,
                                    Modifier.fillMaxWidth().heightIn(max = CompactInspector).panel("panel.inspector").verticalScroll(rememberScrollState()).padding(bottom = 18.dp),
                                )
                            }
                        }
                    }
                }
                CarryGhost(carry) { preset, over ->
                    Box(Modifier.background(if (over) AtriumTokens.current.controlFill else AtriumTokens.current.surface, RoundedCornerShape(AtriumShape.Control)).padding(horizontal = 10.dp, vertical = 5.dp)) {
                        PaperText(if (over) "Add ${preset.name} here" else preset.name, AtriumType.Body, if (over) AtriumTokens.current.onControlFill else AtriumTokens.current.text, FontWeight.SemiBold)
                    }
                }
                if (naming) {
                    SaveAsDialog(scene, session, onDone = {
                        naming = false
                        keys.requestFocus()
                    })
                }
                if (palette) {
                    CommandPalette(
                        actions,
                        onRun = { action ->
                            action.run()
                            palette = false
                            // Save as opens a dialog whose field takes the keys, and gives them back when it closes.
                            if (!naming) keys.requestFocus()
                        },
                        onClose = closePalette,
                    )
                }
            }
        }
    }
}

@Composable
private fun PanelTabs(shown: List<Panel>, selected: Panel, onSelect: (Panel) -> Unit) {
    // Three tabs fit the narrowest panel; past that they share the width and are cut short.
    Row(Modifier.fillMaxWidth().padding(start = 8.dp, end = 8.dp, top = 12.dp, bottom = 8.dp)) {
        shown.forEach { entry ->
            PaperText(
                entry.name,
                AtriumType.Subtitle,
                if (entry == selected) AtriumTokens.current.text else AtriumTokens.current.textMuted,
                if (entry == selected) FontWeight.Bold else FontWeight.Normal,
                singleLine = true,
                modifier = Modifier.weight(1f, fill = false).clickable(role = Role.Tab) { onSelect(entry) }.semantics { this.selected = entry == selected }.padding(horizontal = 9.dp, vertical = 4.dp),
            )
        }
    }
}

/** A hairline across. */
@Composable
private fun Rule() {
    Box(Modifier.fillMaxWidth().height(1.dp).background(AtriumTokens.current.divider))
}

/** The three parts of the editor. Map is a tab only where the window is too narrow to show it beside the lists. */
private enum class Panel { Layers, Library, History, Map }

/** From this width the three panels stand side by side. */
private val WideFrom = 900.dp

/** How much of a narrow window the inspector may take under the map. */
private val CompactInspector = 300.dp
