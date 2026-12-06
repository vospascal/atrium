package atrium.app.control

import atrium.engine.ChannelMode
import atrium.engine.Command
import atrium.engine.HeadTrackingStatus
import atrium.engine.Output
import atrium.engine.Position
import atrium.engine.RenderMode
import atrium.engine.Telemetry
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Centre head: under the volume on Now Playing and on Settings' Now playing, while a head is tracked. */
class CentreHeadTest {
    private fun playing(status: HeadTrackingStatus, block: (AppFixture) -> Unit) = AppFixture(heightDp = 1200).use { fixture ->
        fixture.app.editing = false
        fixture.app.session.telemetry = Telemetry(
            sources = emptyList(),
            peaksDb = listOf(-20f, -20f),
            output = Output(RenderMode.HRTF, ChannelMode.STEREO),
            channelsInUse = emptyList(),
            volume = .5f,
            listenerFacing = Position(-1f, 0f, 0f),
            headTracking = status,
        )
        block(fixture)
    }

    private fun AppFixture.centred() = engine.calls.map { it.first }.filter { it == Command.ListenerHeadCentre }.size

    @Test
    fun nowPlayingCentresATrackedHead() = playing(HeadTrackingStatus.RECEIVING) { fixture ->
        fixture.press("player.centre-head")
        assertEquals(1, fixture.centred())
    }

    @Test
    fun withNoHeadMovementNowPlayingOffersNoCentring() = playing(HeadTrackingStatus.WAITING) { fixture ->
        assertFalse(fixture.has("player.centre-head"))
    }

    @Test
    fun settingsSaysWhereTheHeadFacesAndCentresIt() = playing(HeadTrackingStatus.RECEIVING) { fixture ->
        fixture.openPage("now-playing")
        assertTrue(fixture.said("output.head").startsWith("Facing"), fixture.said("output.head"))
        fixture.press("output.centre-head")
        assertEquals(1, fixture.centred())
    }

    @Test
    fun settingsHasNoHeadTrackingWhenItIsOff() = playing(HeadTrackingStatus.OFF) { fixture ->
        fixture.openPage("now-playing")
        assertFalse(fixture.has("output.centre-head"))
    }
}
