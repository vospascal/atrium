package atrium.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import atrium.engine.listScenes
import atrium.app.editor.Editor
import atrium.app.ui.Look
import atrium.app.player.Player
import atrium.app.session.LocalGestures
import atrium.app.session.RunSession
import atrium.app.session.Session
import atrium.app.editor.Workspace

/**
 * Everything the app is: the engine [session], how it [look]s, how the editor is laid out
 * ([workspace]) and which of its two faces shows. It is made once, outside the window, so
 * the platform can read it for what is not the window's own business: the desktop's control
 * channel draws a picture of it at another size and reads the engine from it.
 */
@Stable
internal class AppState(settings: SettingsStore, val sceneDirectory: String, silent: Boolean = false) {
    val session = Session(settings, silent)
    val look = Look(settings)
    val workspace = Workspace(settings)

    /** Whether the editor shows instead of the player. */
    var editing by mutableStateOf(false)
}

/**
 * The app: a player for the scenes in the state's directory, and an editor for
 * the one playing. Both drive the same in-process engine. [onEditing] tells
 * the host when the editor opens and closes, so a desktop window can make
 * room for its three panels. [control], where the platform has one, is kept
 * on whichever engine plays.
 */
@Composable
internal fun AtriumApp(app: AppState, onEditing: (Boolean) -> Unit = {}, control: AgentControl? = null) {
    RunSession(app.session, control)

    // The editor opens with or without a scene: without one it offers the scenes to open.
    LaunchedEffect(app.editing) { onEditing(app.editing) }
    AtriumScreens(app, app.look, control)
}

/**
 * What the window shows: the player or the editor, in [look]. Nothing in it starts or closes an
 * engine, so a picture of it can be drawn from a scene of its own while the window goes on; a
 * picture in another look than the person chose passes its own.
 */
@Composable
internal fun AtriumScreens(app: AppState, look: Look, control: AgentControl?) {
    val session = app.session
    val scenes = remember(app.sceneDirectory, session.saves) { runCatching { listScenes(app.sceneDirectory) } }

    // The controls say when a drag begins and ends; the session names what it edits by that.
    CompositionLocalProvider(LocalGestures provides session.gestures) {
        if (app.editing) {
            Editor(session.request?.scene, scenes.getOrNull().orEmpty(), app.sceneDirectory, session, look, app.workspace, onBack = { app.editing = false })
        } else {
            Player(scenes, session, look, control, onEdit = { app.editing = true })
        }
    }
}
