package atrium.app

import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import atrium.app.control.AppControl
import atrium.app.control.ControlChannel
import atrium.app.control.WindowSurface
import atrium.app.control.paintApp
import java.awt.Dimension
import kotlin.system.exitProcess

/** The player is a phone-shaped column; the editor needs room for three panels. */
private val PlayerWindow = DpSize(440.dp, 900.dp)
private val EditorWindow = DpSize(1240.dp, 900.dp)

fun main(args: Array<String>) {
    val options = try {
        LaunchOptions.read(args, System.getenv())
    } catch (unreadable: IllegalArgumentException) {
        System.err.println(unreadable.message)
        exitProcess(2)
    }
    if (isMacOS) System.setProperty("apple.awt.enableTemplateImages", "true")
    application {
        val state = rememberWindowState(size = PlayerWindow)
        val app = remember { AppState(platformSettings(), options.sceneDirectory, options.silent) }
        Window(onCloseRequest = ::exitApplication, title = "Atrium", state = state) {
            DisposableEffect(window) {
                val branding = installMacBranding(window, ::exitApplication)
                onDispose { branding?.close() }
            }
            LaunchedEffect(window) { window.minimumSize = Dimension(360, 640) }
            // The control channel is the desktop's own: it reads this window and draws this app. It is off
            // until `--control`, ATRIUM_CONTROL_PORT or the switch in Settings turns it on.
            val channel = remember(window) {
                lateinit var channel: ControlChannel
                channel = ControlChannel(
                    AppControl(WindowSurface(window), refresh = app.session::syncWithEngine, paint = { request -> paintApp(app, channel, request) }),
                    firstPort = options.controlPort ?: 0,
                )
                channel
            }
            DisposableEffect(channel) { onDispose { channel.close() } }
            LaunchedEffect(channel) { if (options.controlPort != null) channel.turn(true) }
            AtriumApp(
                app,
                onEditing = { editing -> state.size = if (editing) EditorWindow else PlayerWindow },
                control = channel,
            )
        }
    }
}
