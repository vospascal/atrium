package atrium.app

import atrium.engine.Engine

/**
 * A way for a program on this machine to drive the running app, as a person does: the engine's
 * control channel with the app's own `ui.*` methods behind it. The desktop app offers it; a
 * platform without one passes none, and Settings then shows nothing about it.
 *
 * The channel's server belongs to an engine and ends with it, so [attach] and [detach] are called
 * where the app starts and closes engines, and the same port is bound again for the next one.
 */
internal interface AgentControl {
    /** The port on `127.0.0.1` the channel listens on, or null while it is off. */
    val port: Int?

    /** Why the channel did not start or lost its engine, in words fit to show; null when it is on or off. */
    val failure: String?

    /** Switch the channel on, or off. */
    fun turn(on: Boolean)

    /** [engine] has started and plays the scene: the channel serves from it from now on. */
    fun attach(engine: Engine)

    /** [engine] is about to close: the channel lets go of it first, so its port is free for the next. */
    fun detach(engine: Engine)
}
