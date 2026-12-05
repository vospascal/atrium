package atrium.app.control

import atrium.engine.Command
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * A setup's calibration: how loud its output plays full scale, so a scene is heard at its real level. It is the
 * setup's, chosen in the editor under Calibration (folded away until asked for) and applied with the setup.
 */
class CalibrationTest {
    /** The editor of the setup in use (Desk, which the meadow plays on), tall enough that all of it is drawn. */
    private fun inEditor(block: (AppFixture) -> Unit) = AppFixture(heightDp = 2600).use { fixture ->
        val output = fixture.app.session.output
        output.choose(output.setups[1])
        fixture.until("desk playing") { output.playing?.name == "Desk" && !output.switching }
        fixture.engine.calls.clear()
        fixture.openPage("room-setup")
        fixture.press("setups.edit.Desk")
        fixture.press("setup.editor.calibration")
        block(fixture)
    }

    private fun AppFixture.calibrations() = sent<Command.OutputCalibration>()

    @Test
    fun offUntilChosenAndNoSliderMeanwhile() = inEditor { fixture ->
        assertEquals(true, fixture.node("setup.editor.calibration.off").state.selected, "off at first")
        assertTrue(fixture.inspect().none { it.role == "slider" && it.name == "Full scale" })
        assertNull(fixture.app.session.output.calibration)
    }

    /** Laptop speakers say 80 dB SPL: the slider appears, Save plays the setup with it, and the engine is told it again after the build. */
    @Test
    fun aPresetIsTheSetupsAndSaveTellsTheEngine() = inEditor { fixture ->
        fixture.press("setup.editor.calibration.laptop")
        assertEquals(80.0, fixture.inspect().single { it.role == "slider" && it.name == "Full scale" }.state.value)
        assertTrue(fixture.inspect().any { it.name == "Full scale is 80 dB SPL" })
        assertEquals("Calibration: 80 dB SPL", fixture.said("setup.editor.calibration"))
        assertNull(fixture.app.session.output.calibration, "kept only by Save")

        fixture.press("setup.editor.save")
        fixture.until("the engine told") { fixture.calibrations().isNotEmpty() }
        assertEquals(80f, fixture.calibrations().last().fullScaleDbSpl)
        assertEquals(80f, fixture.sent<Command.OutputListen>().last().setup?.calibration, "it travels with the setup")
        assertEquals(80f, fixture.app.session.output.calibration)

        fixture.app.session.output.followSetup()
        assertEquals(80f, fixture.calibrations().last().fullScaleDbSpl, "a scene that starts is told again")
    }

    @Test
    fun choosingASetupWithoutOneClearsTheEnginesCalibration() = inEditor { fixture ->
        fixture.press("setup.editor.calibration.laptop")
        fixture.press("setup.editor.save")
        fixture.until("kept") { fixture.app.session.output.calibration == 80f }
        fixture.until("told") { fixture.calibrations().isNotEmpty() }
        val output = fixture.app.session.output
        output.choose(output.setups[0])
        fixture.until("headphones playing") { output.playing?.name == "Headphones" && !output.switching }
        fixture.until("told none") { fixture.calibrations().last().fullScaleDbSpl == null }
        val before = fixture.calibrations().size
        output.followSetup()
        assertEquals(before, fixture.calibrations().size, "with none, a new scene is told nothing")
    }

    /** The slider sets whole decibels: a click three quarters along 60 to 120 is 105. */
    @Test
    fun theSliderSetsWholeDecibels() = inEditor { fixture ->
        fixture.press("setup.editor.calibration.headphones")
        val slider = fixture.inspect().single { it.role == "slider" && it.name == "Full scale" }
        fixture.ask("ui.click", """{"x":${slider.rect.x + slider.rect.width * .75},"y":${slider.rect.centreY}}""")
        assertEquals("Calibration: 105 dB SPL", fixture.said("setup.editor.calibration"))
    }
}
