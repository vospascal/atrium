package atrium.app.control

import atrium.engine.Command
import atrium.engine.Engine
import atrium.engine.SceneKind
import java.net.InetSocketAddress
import java.net.Socket
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * The channel end to end inside one process: a real engine's server on a real socket, the app's handler behind
 * it. The engines are empty listening sessions, so there is nothing to hear whatever the volume; the scene the
 * handler looks at is the recording fixture, so no sound plays.
 */
class ControlChannelTest {
    private fun talk(port: Int, line: String): String =
        Socket().use { socket ->
            socket.connect(InetSocketAddress("127.0.0.1", port), 5_000)
            socket.soTimeout = 30_000
            socket.getOutputStream().apply { write((line + "\n").toByteArray()); flush() }
            socket.getInputStream().bufferedReader().readLine()
        }

    /** A request over the socket reaches the handler on the server's thread, and what it reads and presses is the window's. */
    @Test
    fun uiRequestsReachTheHandlerOverTheSocket() = AppFixture().use { fixture ->
        val channel = ControlChannel(fixture.control)
        val engine = Engine.newScene(SceneKind.LISTENING, null, null)
        try {
            channel.attach(engine)
            channel.turn(true)
            val port = assertNotNull(channel.port, channel.failure)

            val inspected = talk(port, """{"id":1,"method":"ui.inspect"}""")
            assertTrue(""""ok":true""" in inspected && """"id":"frog"""" in inspected && """"role":"pin"""" in inspected, inspected.take(300))

            val clicked = talk(port, """{"id":2,"method":"ui.click","params":{"target":"layers.ear.robin"}}""")
            assertTrue(""""clicked":"layers.ear.robin"""" in clicked, clicked)
            assertTrue(fixture.engine.calls.any { it.first == Command.SoundMute("robin", true) }, "calls: ${fixture.engine.calls}")

            // The server is the engine's own: its other methods answer too.
            assertTrue(""""kind":"listening"""" in talk(port, """{"id":3,"method":"engine.query","params":{"query":{"query":"scene.describe"}}}"""))

            val failed = talk(port, """{"id":4,"method":"ui.click","params":{"target":"nothing here"}}""")
            assertTrue(""""ok":false""" in failed && "nothing in the window" in failed, failed)
        } finally {
            channel.close()
            engine.close()
        }
    }

    /** The app replaces its engine for every scene; the channel moves to the new one on the port it had. */
    @Test
    fun theChannelFollowsTheEngineOnTheSamePort() = AppFixture().use { fixture ->
        val channel = ControlChannel(fixture.control)
        val first = Engine.newScene(SceneKind.LISTENING, null, null)
        val second = Engine.newScene(SceneKind.NATURE, null, null)
        try {
            channel.attach(first)
            channel.turn(true)
            val port = assertNotNull(channel.port, channel.failure)
            assertTrue(""""kind":"listening"""" in talk(port, """{"id":1,"method":"engine.query","params":{"query":{"query":"scene.describe"}}}"""))

            channel.detach(first)
            first.close()
            channel.attach(second)
            assertEquals(port, channel.port)
            assertTrue(""""kind":"nature"""" in talk(port, """{"id":2,"method":"engine.query","params":{"query":{"query":"scene.describe"}}}"""))
            assertTrue(""""ok":true""" in talk(port, """{"id":3,"method":"ui.inspect"}"""))
        } finally {
            channel.close()
            second.close()
        }
    }
}
