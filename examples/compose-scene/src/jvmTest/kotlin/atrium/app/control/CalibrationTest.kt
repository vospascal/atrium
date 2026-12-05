package atrium.app.control

import atrium.engine.Command
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Settings' calibration: how loud this output plays full scale, so a scene is heard at its real level. */
class CalibrationTest {
    /** The player's Settings tab, with the meadow playing. */
    private fun inSettings(block: (AppFixture) -> Unit) = AppFixture().use { fixture ->
        fixture.app.editing = false
        val tab = fixture.inspect().first { it.name == "Settings" && it.role == "tab" }
        fixture.ask("ui.click", """{"x":${tab.rect.centreX},"y":${tab.rect.centreY}}""")
        block(fixture)
    }

    private fun AppFixture.click(name: String) {
        val node = inspect("panel.settings").first { it.name == name }
        ask("ui.click", """{"x":${node.rect.centreX},"y":${node.rect.centreY}}""")
    }

    private fun AppFixture.calibrations() = engine.calls.map { it.first }.filterIsInstance<Command.OutputCalibration>()

    @Test
    fun offUntilChosenAndNoSliderMeanwhile() = inSettings { fixture ->
        val nodes = fixture.inspect("panel.settings")
        assertTrue(nodes.any { it.name == "Off" && it.state.selected == true }, "off at first")
        assertTrue(nodes.none { it.role == "slider" && it.name == "Full scale" })
        assertNull(fixture.app.session.calibration)
    }

    /** Laptop speakers say 80 dB SPL to the engine, keep it for the next scene and the next start, and show the slider. */
    @Test
    fun aPresetTellsTheEngineAndIsKept() = inSettings { fixture ->
        fixture.click("Laptop speakers")
        assertEquals(80f, fixture.calibrations().last().fullScaleDbSpl)
        assertEquals(80f, fixture.app.session.calibration)
        val slider = fixture.inspect("panel.settings").single { it.role == "slider" && it.name == "Full scale" }
        assertEquals(80.0, slider.state.value)
        assertTrue(fixture.inspect("panel.settings").any { it.name == "Full scale is 80 dB SPL" })

        fixture.app.session.followCalibration()
        assertEquals(80f, fixture.calibrations().last().fullScaleDbSpl, "a scene that starts is told again")

        fixture.click("Off")
        assertNull(fixture.calibrations().last().fullScaleDbSpl)
        val before = fixture.calibrations().size
        fixture.app.session.followCalibration()
        assertEquals(before, fixture.calibrations().size, "with none, a new scene is told nothing")
    }

    /** The slider sets whole decibels: a click three quarters along 60 to 120 is 105. */
    @Test
    fun theSliderSetsWholeDecibels() = inSettings { fixture ->
        fixture.click("Headphones")
        val slider = fixture.inspect("panel.settings").single { it.role == "slider" && it.name == "Full scale" }
        fixture.ask("ui.click", """{"x":${slider.rect.x + slider.rect.width * .75},"y":${slider.rect.centreY}}""")
        val set = fixture.calibrations().last().fullScaleDbSpl ?: error("a calibration")
        assertEquals(105f, set)
    }
}
