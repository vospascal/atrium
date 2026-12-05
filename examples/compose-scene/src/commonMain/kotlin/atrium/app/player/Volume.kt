package atrium.app.player

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import atrium.app.session.Session

/**
 * The listening volume, 0 to 1, as the player shows it wherever it offers it (Now Playing and
 * Settings): the listener's own, like a mute, not saved and not undone (`Session.setVolume`).
 * Once touched, it shows what was set rather than the engine's report from up to a frame interval
 * ago; nothing else changes the volume, so the two only differ while the engine catches up.
 */
internal class ListeningVolume(private val session: Session) {
    private var held by mutableStateOf<Float?>(null)

    /** The volume to draw. */
    val level: Float get() = held ?: session.telemetry?.volume ?: 0f

    /** Set it to [level] (0 to 1). */
    fun set(level: Float) {
        held = level
        session.setVolume(level)
    }
}

/** The listening volume of [session]'s running engine, held afresh for each engine. */
@Composable
internal fun rememberListeningVolume(session: Session): ListeningVolume =
    remember(session, session.engine) { ListeningVolume(session) }
