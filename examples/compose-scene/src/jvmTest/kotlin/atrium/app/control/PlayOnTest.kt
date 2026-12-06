package atrium.app.control

import atrium.app.session.PlayOn
import atrium.engine.Command
import atrium.engine.EngineException
import atrium.engine.NetworkReceiver
import atrium.engine.OutputMode
import atrium.engine.ReceiverLayout
import atrium.engine.ReceiverProtocol
import atrium.engine.Room
import atrium.engine.setupForSpeakers
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

internal fun denonReceiver() = NetworkReceiver(
    "Denon AVR-X2800H", ReceiverProtocol.AIR_PLAY, "Denon AVR-X2800H", listOf(ReceiverLayout.STEREO),
    "AirPlay music input, two channels", false, false, "192.168.1.3:7000",
)

internal fun appleTvReceiver(paired: Boolean) = NetworkReceiver(
    "Living Room", ReceiverProtocol.AIR_PLAY, "AppleTV5,3",
    listOf(ReceiverLayout.FIVE_ONE, ReceiverLayout.FOUR_ONE, ReceiverLayout.STEREO),
    "AirPlay video input: a Dolby stream, passed on over HDMI", true, paired, "192.168.1.5:7000",
)

/** A speaker with no screen whose flags ask for a PIN: stereo, paired once like an Apple TV. */
internal fun speakerWithPin(paired: Boolean) = NetworkReceiver(
    "Kitchen", ReceiverProtocol.AIR_PLAY, "AirPort10,115", listOf(ReceiverLayout.STEREO),
    "AirPlay music input, two channels", true, paired, "192.168.1.8:7000",
)

/**
 * The Settings tab's two dropdown cards, driven as a hand would: **Play on** (this computer and the receivers the
 * network answers, an unpaired Apple TV asking for its PIN there) and **Listening setup**, with the question before a
 * layout is cast in stereo. The engine records, so no sound is played anywhere.
 */
class PlayOnTest {
    private val denon = denonReceiver()
    private val denonAddress = "192.168.1.3:7000"
    private val appleTvAddress = "192.168.1.5:7000"
    private val living = setupForSpeakers("Living room", OutputMode.SURROUND51, Room(5f, 6f, 2.6f))

    /** Settings' Now playing page, with the meadow playing and the receivers [found] as what the network answers. */
    private fun onNowPlaying(found: () -> List<NetworkReceiver> = { listOf(denon, appleTvReceiver(true)) }, block: (AppFixture) -> Unit) = AppFixture().use { fixture ->
        fixture.openPage("listening")
        fixture.app.session.output.receivers.find = { found() }
        block(fixture)
    }

    private fun AppFixture.listens() = sent<Command.OutputListen>()

    private fun AppFixture.openPlayOn() {
        press("output.playon")
        until("the receivers listed") { has("output.playon.$denonAddress") }
    }

    @Test
    fun nothingIsSearchedUntilTheMenuIsOpened() {
        var asked = 0
        onNowPlaying({ asked++; emptyList() }) { fixture ->
            assertEquals(0, asked)
            fixture.press("output.playon")
            fixture.until("asked once") { asked == 1 }
            assertTrue(fixture.has("output.playon.here"))
        }
    }

    /** This computer first, each receiver by name with what it carries, and a way to look again. */
    @Test
    fun theMenuListsThisComputerAndEachReceiverWithWhatItCarries() = onNowPlaying { fixture ->
        fixture.openPlayOn()
        assertEquals("This computer", fixture.node("output.playon.here").name)
        assertEquals(true, fixture.node("output.playon.here").state.selected)
        assertEquals("Denon AVR-X2800H", fixture.node("output.playon.$denonAddress").name)
        assertEquals("Living Room", fixture.node("output.playon.$appleTvAddress").name)
        assertEquals("AirPlay · stereo only", fixture.detail("output.playon.$denonAddress"))
        assertEquals("AirPlay · up to 5.1", fixture.detail("output.playon.$appleTvAddress"))
        assertEquals("Look again", fixture.node("output.playon.look").name)
    }

    /** A receiver that carries the setup is sent it at once: the setup itself, with the receiver beside it. */
    @Test
    fun aReceiverThatCarriesTheLayoutIsChosenAtOnce() = onNowPlaying { fixture ->
        fixture.app.session.output.save(living, null) {}
        fixture.app.session.output.choose(living)
        fixture.until("the setup chosen") { fixture.app.session.output.playing == living }
        fixture.openPlayOn()
        fixture.press("output.playon.$appleTvAddress")
        fixture.until("sent") { fixture.listens().size == 2 }
        assertEquals(Command.OutputListen(living, appleTvAddress), fixture.listens().last())
        fixture.until("named on the card") { fixture.node("output.playon").name == "Play on: Living Room" }
        assertEquals("Living room", fixture.app.session.output.selected.name, "the setup is never changed")
    }

    /** The stereo ask: the receiver takes two channels, the setup is 5.1; Cancel changes nothing, Cast in stereo sends the setup as it is. */
    @Test
    fun aStereoOnlyReceiverIsAskedBeforeALargerLayoutIsCastToIt() = onNowPlaying { fixture ->
        val output = fixture.app.session.output
        output.save(living, null) {}
        output.choose(living)
        fixture.until("5.1 chosen") { output.playing == living }
        val before = fixture.listens().size

        fixture.openPlayOn()
        fixture.press("output.playon.$denonAddress")
        fixture.until("the question") { fixture.has("output.ask.question") }
        assertEquals("Denon AVR-X2800H plays stereo only. Cast Living room in stereo?", fixture.said("output.ask.question"))
        assertEquals("Cast in stereo", fixture.node("output.ask.confirm").name)

        fixture.press("output.ask.cancel")
        assertTrue(!fixture.has("output.ask.question"))
        assertEquals(before, fixture.listens().size, "nothing was sent")
        assertNull(output.playOn)
        assertEquals(living, output.selected, "the setup is never changed")

        fixture.openPlayOn()
        fixture.press("output.playon.$denonAddress")
        fixture.until("the question again") { fixture.has("output.ask.confirm") }
        fixture.press("output.ask.confirm")
        fixture.until("sent") { fixture.listens().size == before + 1 }
        assertEquals(Command.OutputListen(living, denonAddress), fixture.listens().last(), "the setup is sent whole: the engine casts it as its front pair")
        assertEquals(PlayOn(denonAddress, "Denon AVR-X2800H"), output.playOn)
        assertEquals(living, output.selected)
    }

    /** A pair needs no question. */
    @Test
    fun aStereoSetupIsSentToAStereoReceiverWithoutAsking() = onNowPlaying { fixture ->
        fixture.app.session.output.choose(fixture.app.session.output.setups[1])
        fixture.until("desk chosen") { fixture.app.session.output.playing?.name == "Desk" }
        fixture.openPlayOn()
        fixture.press("output.playon.$denonAddress")
        fixture.until("sent") { fixture.listens().any { it.playOn == denonAddress } }
        assertTrue(!fixture.has("output.ask.question"))
    }

    /** Choosing the 5.1 setup while a stereo-only receiver is chosen asks the same, and the setup waits for the answer. */
    @Test
    fun choosingALargerSetupOnAStereoOnlyReceiverIsAskedToo() = onNowPlaying { fixture ->
        val output = fixture.app.session.output
        output.save(living, null) {}
        output.chooseReceiver(PlayOn(denonAddress, "Denon AVR-X2800H"))
        fixture.until("the receiver chosen") { output.playingOn != null }
        fixture.press("output.setup")
        fixture.until("the setups listed") { fixture.has("output.setup.Living room") }
        assertEquals("Room speakers · 5.1", fixture.detail("output.setup.Living room"), "each row says what the setup is")
        fixture.press("output.setup.Living room")
        fixture.until("the question") { fixture.has("output.ask.question") }
        assertEquals("Denon AVR-X2800H plays stereo only. Cast Living room in stereo?", fixture.said("output.ask.question"))
        assertEquals("Headphones", output.selected.name, "not chosen until it is answered")
        fixture.press("output.ask.cancel")
        assertEquals("Headphones", output.selected.name)
        fixture.press("output.setup")
        fixture.until("the setups listed") { fixture.has("output.setup.Living room") }
        fixture.press("output.setup.Living room")
        fixture.until("the question") { fixture.has("output.ask.confirm") }
        fixture.press("output.ask.confirm")
        fixture.until("chosen") { output.selected.name == "Living room" }
        fixture.until("sent") { fixture.listens().any { it.setup == living && it.playOn == denonAddress } }
    }

    @Test
    fun theSetupsAreListedWithWhatEachIs() = onNowPlaying { fixture ->
        fixture.press("output.setup")
        fixture.until("listed") { fixture.has("output.setup.Desk") }
        assertEquals(true, fixture.node("output.setup.Headphones").state.selected)
        assertEquals(false, fixture.node("output.setup.Desk").state.selected)
        assertEquals("Headphones", fixture.detail("output.setup.Headphones"))
        assertEquals("Room speakers · 2.0", fixture.detail("output.setup.Desk"))
        fixture.press("output.setup.Desk")
        fixture.until("sent") { fixture.listens().isNotEmpty() }
        assertEquals(Command.OutputListen(fixture.app.session.output.setups[1], null), fixture.listens().single())
        fixture.until("on the card") { fixture.node("output.setup").name == "Listening setup: Desk" }
        fixture.until("the line says it") { fixture.said("output.line") == "Stereo · Automatic" }
    }

    /** What the engine refuses is written under the cards; what played before keeps playing. */
    @Test
    fun theEnginesRefusalIsShownUnderTheCards() = onNowPlaying { fixture ->
        fixture.engine.refusal = EngineException.Audio("the Left speaker is outside the room")
        fixture.press("output.setup")
        fixture.until("listed") { fixture.has("output.setup.Desk") }
        fixture.press("output.setup.Desk")
        fixture.until("the reason") { fixture.has("output.note") }
        assertEquals("the Left speaker is outside the room", fixture.said("output.note"))
        assertEquals("Headphones", fixture.app.session.output.selected.name)
        assertEquals("Listening setup: Headphones", fixture.node("output.setup").name)
    }

    /** A receiver that did not answer when asked to play is refused with its reason and the card stays on what played. */
    @Test
    fun aReceiverThatDoesNotAnswerSaysSo() = onNowPlaying { fixture ->
        fixture.engine.refusal = EngineException.Audio("Living Room did not answer")
        fixture.openPlayOn()
        fixture.press("output.playon.$appleTvAddress")
        fixture.until("the reason") { fixture.has("output.note") }
        assertEquals("Living Room did not answer", fixture.said("output.note"))
        assertEquals("Play on: This computer", fixture.node("output.playon").name)
    }

    @Test
    fun aGoogleCastReceiverIsListedButCannotBeChosenYet() {
        val cast = denon.copy(name = "Kitchen", protocol = ReceiverProtocol.CAST, address = "192.168.1.9:8009", pairsWithPin = false)
        onNowPlaying({ listOf(cast) }) { fixture ->
            fixture.press("output.playon")
            fixture.until("listed") { fixture.has("output.playon.192.168.1.9:8009") }
            val row = fixture.node("output.playon.192.168.1.9:8009")
            assertTrue(!row.enabled)
            assertEquals("Sending to Google Cast is not built yet.", row.state.detail)
        }
    }

    @Test
    fun nobodyAnsweringPointsToTheLocalNetworkPermission() = onNowPlaying({ emptyList() }) { fixture ->
        fixture.press("output.playon")
        fixture.until("the note") { fixture.has("output.playon.note") }
        assertTrue(fixture.said("output.playon.note").startsWith("No receiver answered"))
    }

    @Test
    fun aNetworkThatCannotBeListenedToSaysWhy() = onNowPlaying({ error("no multicast here") }) { fixture ->
        fixture.press("output.playon")
        fixture.until("the note") { fixture.has("output.playon.note") }
        assertEquals("no multicast here", fixture.said("output.playon.note"))
    }

    /** What the Apple TV is when asked: it is paired once [finish] has been given the right PIN. */
    private class Network(var paired: Boolean = false) {
        val started = mutableListOf<String>()
        val finished = mutableListOf<Pair<String, String>>()
        var startFails: String? = null
        var finishFails: String? = null
        val asked = mutableListOf<String>()

        fun found() = listOf(denonReceiver(), appleTvReceiver(paired), speakerWithPin(paired))
    }

    private fun AppFixture.network(network: Network) {
        val search = app.session.output.receivers
        search.find = { network.found() }
        search.start = { address -> network.startFails?.let { error(it) } ?: network.started.add(address) }
        search.finish = { address, pin ->
            network.finishFails?.let { error(it) }
            network.finished += address to pin
            network.paired = true
        }
        // Only the Denon answers when asked by address; nothing else is there.
        search.ask = { address ->
            network.asked += address
            if (address == "192.168.1.3") denonReceiver() else error("Nothing answered at $address")
        }
    }

    private fun AppFixture.askForPairing(network: Network) {
        network(network)
        press("output.playon")
        until("listed") { has("output.playon.$appleTvAddress") }
        press("output.playon.$appleTvAddress")
    }

    /** An Apple TV that is not paired asks for its PIN where it is chosen; once paired it is chosen as if it had been all along. */
    @Test
    fun anUnpairedAppleTvAsksForItsPinAndIsChosenOnceItIsPaired() = AppFixture().use { fixture ->
        fixture.openPage("listening")
        val network = Network()
        fixture.askForPairing(network)
        fixture.until("the PIN field") { fixture.has("output.pair.pin") }
        assertEquals(listOf(appleTvAddress), network.started)
        assertEquals(false, fixture.node("output.pair.finish").enabled, "nothing to finish before a PIN is typed")

        fixture.typeInto("output.pair.pin", "4a7 21x")
        assertEquals("4721", fixture.detail("output.pair.pin"), "digits only")
        fixture.press("output.pair.finish")
        fixture.until("chosen") { fixture.app.session.output.playOn?.address == appleTvAddress }
        assertEquals(listOf(appleTvAddress to "4721"), network.finished)
        assertTrue(!fixture.has("output.pair.pin"), "the dialog closes")
        fixture.until("sent") { fixture.listens().any { it.playOn == appleTvAddress } }
    }

    /** A speaker that asks for a PIN gets the same dialog, saying where a speaker's PIN is; paired, it plays. */
    @Test
    fun aSpeakerThatAsksForAPinIsPairedTheSameWay() = AppFixture().use { fixture ->
        fixture.openPage("listening")
        val network = Network()
        fixture.network(network)
        fixture.press("output.playon")
        fixture.until("listed") { fixture.has("output.playon.192.168.1.8:7000") }
        fixture.press("output.playon.192.168.1.8:7000")
        fixture.until("the PIN field") { fixture.has("output.pair.pin") }
        assertEquals(listOf("192.168.1.8:7000"), network.started)
        assertTrue(fixture.inspect().any { "or the one set for it in its own app" in it.name }, "says where a speaker's PIN is")
        fixture.typeInto("output.pair.pin", "123456")
        fixture.press("output.pair.finish")
        fixture.until("chosen") { fixture.app.session.output.playOn?.address == "192.168.1.8:7000" }
        assertEquals(listOf("192.168.1.8:7000" to "123456"), network.finished)
    }

    /** A receiver the network does not announce is asked for by its address, listed and chosen; a wrong address says so. */
    @Test
    fun aReceiverIsAddedByItsAddress() = AppFixture().use { fixture ->
        fixture.openPage("listening")
        val network = Network()
        fixture.network(network)
        fixture.app.session.output.receivers.find = { emptyList() }
        fixture.press("output.playon")
        fixture.until("the entry") { fixture.has("output.playon.address") }
        fixture.press("output.playon.address")
        fixture.until("the field") { fixture.has("output.address.field") }
        assertEquals(false, fixture.node("output.address.add").enabled, "nothing to add before an address is typed")

        fixture.typeInto("output.address.field", "192.168.1.99")
        fixture.press("output.address.add")
        fixture.until("the reason") { fixture.has("output.address.failure") }
        assertEquals("Nothing answered at 192.168.1.99", fixture.said("output.address.failure"))

        fixture.replaceText("output.address.field", "192.168.1.3")
        fixture.press("output.address.add")
        fixture.until("chosen") { fixture.app.session.output.playOn?.address == "192.168.1.3:7000" }
        assertEquals(listOf("192.168.1.99", "192.168.1.3"), network.asked)
        assertTrue(!fixture.has("output.address.field"), "the dialog closes")
        assertTrue(fixture.app.session.output.receivers.found.orEmpty().any { it.address == "192.168.1.3:7000" }, "listed")
    }

    @Test
    fun aReceiverThatDoesNotShowAPinSaysSoAndCanBeAskedAgain() = AppFixture().use { fixture ->
        fixture.openPage("listening")
        val network = Network().apply { startFails = "The Living Room did not answer" }
        fixture.askForPairing(network)
        fixture.until("the reason") { fixture.has("output.pair.failure") }
        assertEquals("The Living Room did not answer", fixture.said("output.pair.failure"))
        assertTrue(!fixture.has("output.pair.pin"))
        network.startFails = null
        fixture.press("output.pair.again")
        fixture.until("the PIN field") { fixture.has("output.pair.pin") }
        assertTrue(!fixture.has("output.pair.failure"), "the old failure is gone once asked again")
    }

    /** A wrong PIN is the receiver's refusal, shown; the pairing ends, so a new PIN is asked for. */
    @Test
    fun aWrongPinIsShownAndEndsThePairing() = AppFixture().use { fixture ->
        fixture.openPage("listening")
        val network = Network().apply { finishFails = "That PIN was not accepted" }
        fixture.askForPairing(network)
        fixture.until("the PIN field") { fixture.has("output.pair.pin") }
        fixture.typeInto("output.pair.pin", "0000")
        fixture.press("output.pair.finish")
        fixture.until("the reason") { fixture.has("output.pair.failure") }
        assertEquals("That PIN was not accepted", fixture.said("output.pair.failure"))
        assertEquals(false, network.paired)
        assertNull(fixture.app.session.output.playOn)
        assertTrue(fixture.has("output.pair.again"))
        fixture.press("output.pair.cancel")
        assertTrue(!fixture.has("output.pair.again"))
    }
}
