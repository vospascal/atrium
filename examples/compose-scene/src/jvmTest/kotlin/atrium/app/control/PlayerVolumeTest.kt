package atrium.app.control

import atrium.engine.ChannelMode
import atrium.engine.Command
import atrium.engine.HeadTrackingStatus
import atrium.engine.Output
import atrium.engine.Position
import atrium.engine.RenderMode
import atrium.engine.Telemetry
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The listening volume on the player's Now Playing screen, under the transport, while a scene plays. */
class PlayerVolumeTest {
    /** The player (not the editor) with the meadow playing at half volume. */
    private fun playing(block: (AppFixture) -> Unit) = AppFixture().use { fixture ->
        fixture.app.editing = false
        fixture.app.session.telemetry = Telemetry(
            sources = emptyList(),
            peaksDb = listOf(-20f, -20f),
            output = Output(RenderMode.HRTF, ChannelMode.STEREO),
            channelsInUse = emptyList(),
            volume = .5f,
            listenerFacing = Position(0f, 1f, 0f),
            headTracking = HeadTrackingStatus.OFF,
        )
        block(fixture)
    }

    @Test
    fun nowPlayingHasTheVolumeUnderTheTransport() = playing { fixture ->
        val nodes = fixture.inspect("panel.home")
        val volume = nodes.single { it.role == "slider" && it.name == "Volume" }
        assertEquals(.5, volume.state.value, "the engine's volume")
        val play = nodes.first { it.name == "Pause" || it.name == "Play" }
        assertTrue(volume.rect.y > play.rect.y, "under the play button")
        assertTrue(nodes.any { it.name == "50 %" }, "its value said in words")
    }

    /** A click three quarters along the slider sets the volume there, as Settings' slider does. */
    @Test
    fun aClickOnItSetsTheListeningVolume() = playing { fixture ->
        val volume = fixture.inspect("panel.home").single { it.role == "slider" && it.name == "Volume" }
        val x = volume.rect.x + volume.rect.width * .75
        fixture.ask("ui.click", """{"x":$x,"y":${volume.rect.centreY}}""")
        val set = fixture.engine.calls.map { it.first }.filterIsInstance<Command.OutputVolume>().last()
        assertTrue(abs(set.volume - .75f) < .02f, "set to ${set.volume}")
        assertTrue(fixture.inspect("panel.home").any { it.name == "75 %" }, "and shown at once, before the engine reports it")
    }
}
