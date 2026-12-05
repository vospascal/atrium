package atrium.app.control

import atrium.engine.Command
import atrium.engine.NetworkReceiver
import atrium.engine.ReceiverLayout
import atrium.engine.ReceiverProtocol
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Settings' receivers: a search of the network on a press, and what each receiver can be sent. */
class ReceiversTest {
    private val denon = NetworkReceiver(
        "Denon AVR-X2800H", ReceiverProtocol.AIR_PLAY, "Denon AVR-X2800H", listOf(ReceiverLayout.STEREO),
        "AirPlay music input, two channels", true, "192.168.1.3:7000",
    )
    private val appleTv = NetworkReceiver(
        "Living Room", ReceiverProtocol.AIR_PLAY, "AppleTV5,3",
        listOf(ReceiverLayout.FIVE_ONE, ReceiverLayout.FOUR_ONE, ReceiverLayout.STEREO),
        "AirPlay video input: a Dolby stream, passed on over HDMI", false, "192.168.1.5:7000",
    )

    /** The player's Settings tab, with [found] as what the network answers. */
    private fun inSettings(found: () -> List<NetworkReceiver>, block: (AppFixture) -> Unit) = AppFixture().use { fixture ->
        fixture.app.editing = false
        fixture.app.session.receivers.find = { found() }
        val tab = fixture.inspect().first { it.name == "Settings" && it.role == "tab" }
        fixture.ask("ui.click", """{"x":${tab.rect.centreX},"y":${tab.rect.centreY}}""")
        block(fixture)
    }

    private fun AppFixture.press(name: String) {
        val node = inspect("panel.settings").first { it.name == name }
        ask("ui.click", """{"x":${node.rect.centreX},"y":${node.rect.centreY}}""")
    }

    /** Settles the window until [done] holds, or fails after two seconds: the search runs off the UI thread. */
    private fun AppFixture.until(done: (List<InspectedNode>) -> Boolean): List<InspectedNode> {
        val deadline = System.currentTimeMillis() + 2000
        while (true) {
            val nodes = inspect("panel.settings")
            if (done(nodes)) return nodes
            check(System.currentTimeMillis() < deadline) { "never: ${nodes.map { it.name }}" }
            Thread.sleep(20)
        }
    }

    @Test
    fun nothingIsSearchedUntilAsked() {
        var asked = 0
        inSettings({ asked++; emptyList() }) { fixture ->
            assertTrue(fixture.inspect("panel.settings").any { it.name == "Look for receivers" })
            assertEquals(0, asked)
        }
    }

    /** Each receiver by name, with its protocol, model and address, and its layouts and why. */
    @Test
    fun aSearchListsEachReceiverAndWhatItCanBeSent() = inSettings({ listOf(denon, appleTv) }) { fixture ->
        fixture.press("Look for receivers")
        val nodes = fixture.until { nodes -> nodes.count { it.role == "receiver" } == 2 }
        val texts = nodes.map { it.name }
        assertTrue("AirPlay · Denon AVR-X2800H · 192.168.1.3:7000" in texts, "$texts")
        assertTrue("2.0 — AirPlay music input, two channels. Pairs by AirPlay 2 when sent to, with no PIN." in texts, "$texts")
        assertTrue("5.1, 4.1, 2.0 — AirPlay video input: a Dolby stream, passed on over HDMI" in texts, "$texts")
        assertTrue(nodes.any { it.name == "Look again" })
    }

    private fun AppFixture.receiverCommands() = engine.calls.map { it.first }.filterIsInstance<Command.OutputReceiver>()

    /** "Play here" sends the scene to that receiver by its address; "Play on this device" brings it back. */
    @Test
    fun aSceneIsSentToAReceiverAndBroughtBack() = inSettings({ listOf(denon, appleTv) }) { fixture ->
        fixture.press("Look for receivers")
        fixture.until { nodes -> nodes.count { it.name == "Play here" } == 2 }
        fixture.press("Play here")
        fixture.until { nodes -> nodes.any { it.name == "Playing here, in stereo" && it.state.selected == true } }
        assertEquals("192.168.1.3:7000", fixture.receiverCommands().single().receiver)
        assertEquals("192.168.1.3:7000", fixture.app.session.playingOn)

        fixture.press("Play on this device")
        fixture.until { nodes -> nodes.none { it.name == "Playing here, in stereo" } }
        assertEquals(null, fixture.receiverCommands().last().receiver)
        assertEquals(null, fixture.app.session.playingOn)
    }

    @Test
    fun nobodyAnsweringPointsToTheLocalNetworkPermission() = inSettings({ emptyList() }) { fixture ->
        fixture.press("Look for receivers")
        fixture.until { nodes -> nodes.any { it.name.startsWith("No receiver answered") } }
    }

    @Test
    fun aNetworkThatCannotBeListenedToSaysWhy() = inSettings({ error("no multicast here") }) { fixture ->
        fixture.press("Look for receivers")
        fixture.until { nodes -> nodes.any { it.name == "no multicast here" } }
    }
}
