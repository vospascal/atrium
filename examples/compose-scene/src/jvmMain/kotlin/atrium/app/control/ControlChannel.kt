package atrium.app.control

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

import androidx.compose.runtime.mutableStateOf
import atrium.app.AgentControl
import atrium.engine.Engine
import atrium.engine.EngineException
import atrium.engine.SceneKind
import atrium.engine.UiControl
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import javax.swing.SwingUtilities

/**
 * Keeps the engine's control channel on whichever engine the app has, on one port, with [handler]
 * answering `ui.*`.
 *
 * The server belongs to an engine and ends with it, and the app replaces its engine whenever a scene
 * is opened, so the channel is stopped on the engine that goes and started on the one that comes, on the
 * port the first start bound: a client that lost its connection finds the same address. Between scenes
 * (and before the first) there is no engine to serve from. The channel then serves from a **standby**: a
 * new, empty listening session, which has no sound to play and so is silent whatever the volume, and
 * which the app closes the moment a scene starts. The other choice, leaving the server on the last
 * engine, would end it whenever the player stops a scene (the player's pause closes the engine), and
 * the app could not be seen or clicked back into a scene, which is what the channel is for.
 * While on a standby, `engine.*` requests are about its empty scene, not about the player's.
 *
 * Every function but the properties is called on the UI thread; [firstPort] is where the first start
 * binds (0 picks one).
 */
internal class ControlChannel(private val handler: UiControl, private val firstPort: Int = 0) : AgentControl {
    override var port by mutableStateOf<Int?>(null)
        private set
    override var failure by mutableStateOf<String?>(null)
        private set

    private var wanted = false
    private var nextPort = firstPort.coerceIn(0, 65535).toUShort()
    private var printed: Int? = null

    /** The engine whose server runs now, the one the app plays, or the standby. */
    private var serving: Engine? = null
    private var attached: Engine? = null
    private var standby: Engine? = null
    private var buildingStandby = false
    private val builder = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    override fun turn(on: Boolean) {
        if (on) {
            wanted = true
            failure = null
            follow()
        } else {
            wanted = false
            stopServing()
            closeStandby()
            port = null
            failure = null
        }
    }

    override fun attach(engine: Engine) {
        attached = engine
        follow()
    }

    override fun detach(engine: Engine) {
        if (attached === engine) attached = null
        // Its server stops here, before the engine closes and before the next one binds the same port.
        if (serving === engine) stopServing()
        follow()
    }

    /** Switch the channel off for good, as the window closes. */
    fun close() {
        turn(false)
        builder.cancel()
    }

    private fun follow() {
        if (!wanted) return
        val host = attached ?: standby
        if (host == null) {
            buildStandby()
            return
        }
        serve(host)
        // A scene that plays is the host; the standby has done its part.
        if (host === attached) closeStandby()
    }

    private fun serve(host: Engine) {
        if (serving === host) return
        stopServing()
        try {
            host.setUiControl(handler)
            val bound = try {
                host.startControl(nextPort, null, null)
            } catch (taken: EngineException) {
                // The port is not free (something else took it): any free one, and the client is told where.
                if (nextPort.toInt() == 0) throw taken
                host.startControl(0u, null, null)
            }
            nextPort = bound
            serving = host
            port = bound.toInt()
            failure = null
            if (printed != port) {
                printed = port
                System.err.println("Control channel: 127.0.0.1:${bound.toInt()}")
            }
        } catch (failed: EngineException) {
            port = null
            failure = "The control channel did not start: ${failed.message}"
        }
    }

    private fun stopServing() {
        val engine = serving ?: return
        serving = null
        runCatching {
            engine.stopControl()
            engine.setUiControl(null)
        }
    }

    private fun closeStandby() {
        val engine = standby ?: return
        standby = null
        if (serving === engine) stopServing()
        runCatching { engine.close() }
    }

    private fun buildStandby() {
        if (buildingStandby) return
        buildingStandby = true
        builder.launch {
            val built = runCatching { Engine.newScene(SceneKind.LISTENING, null, null) }
            SwingUtilities.invokeLater {
                buildingStandby = false
                val engine = built.getOrNull()
                when {
                    engine == null -> {
                        port = null
                        failure = "The control channel needs an engine and none started: ${built.exceptionOrNull()?.message}"
                    }
                    wanted && attached == null && standby == null -> {
                        standby = engine
                        follow()
                    }
                    else -> runCatching { engine.close() }
                }
            }
        }
    }
}
