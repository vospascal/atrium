package atrium.app.control

import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.unit.Density
import atrium.app.AgentControl
import atrium.app.AppState
import atrium.app.AtriumScreens
import atrium.app.ui.Appearance
import org.jetbrains.skia.Image
import kotlin.math.roundToInt

/**
 * The app drawn at the size and in the theme [request] asks for, without touching the window: the same
 * screens ([AtriumScreens]) over the same engine session, in a scene of their own. What is a person's
 * place in the window rather than the app's (the player's tab, the editor's selected sound and open
 * dialogs) starts at its default there, since it is kept by the screen that shows it; the engine's
 * state, the layout, the look and the mode (player or editor) are the window's.
 */
internal fun paintApp(app: AppState, control: AgentControl?, request: PictureRequest): Image {
    val look = app.look.pictured(if (request.theme == "dark") Appearance.Dark else Appearance.Light)
    val scene = ImageComposeScene(
        (request.widthDp * request.scale).roundToInt(),
        (request.heightDp * request.scale).roundToInt(),
        Density(request.scale),
    ) { AtriumScreens(app, look, control) }
    try {
        // A few frames first, for what composes in the first one (a focus request, a list laid out) to settle.
        var time = 0L
        repeat(Frames) {
            time += FrameNanos
            scene.render(time)
        }
        return scene.render(time + FrameNanos)
    } finally {
        scene.close()
    }
}

private const val Frames = 4
private const val FrameNanos = 16_000_000L
