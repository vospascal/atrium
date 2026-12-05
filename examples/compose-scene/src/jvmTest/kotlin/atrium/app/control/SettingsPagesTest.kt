package atrium.app.control

import atrium.app.ui.Appearance
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The Settings tab: in a wide window a sidebar of its pages (Now playing, Room setup, Appearance, Tools), in the
 * narrow player the two choices and a list that opens the other pages. The player's own screens are as they were:
 * the tabs Home, Scenes and Settings.
 */
class SettingsPagesTest {
    private fun AppFixture.tabs() = inspect().filter { it.role == "tab" && it.name in setOf("Home", "Scenes", "Settings") }.map { it.name }

    @Test
    fun thePlayerKeepsItsThreeTabs() = AppFixture().use { fixture ->
        fixture.app.editing = false
        assertEquals(listOf("Home", "Scenes", "Settings"), fixture.tabs())
        assertTrue(fixture.has("panel.home"))
        assertFalse(fixture.has("output.playon"), "Home is as it was: the choices are in Settings")
    }

    @Test
    fun aWideSettingsTabHasASidebarOfItsPages() = AppFixture().use { fixture ->
        fixture.openPage("listening")
        val items = listOf("listening", "room-setup", "appearance", "tools").map { fixture.node("settings.$it") }
        assertEquals(listOf("Now playing", "Room setup", "Appearance", "Tools"), items.map { it.name })
        assertEquals(items.map { it.rect.y }.sorted(), items.map { it.rect.y }, "in this order, top to bottom")
        assertEquals(true, items[0].state.selected, "Now playing is where it starts")
        assertTrue(fixture.has("output.playon") && fixture.has("output.setup"))
        fixture.press("settings.room-setup")
        assertTrue(fixture.has("setups.new"))
        fixture.press("settings.appearance")
        assertTrue(fixture.has("appearance.theme.dark"))
        fixture.press("settings.tools")
        assertTrue(fixture.has("tools.editor"))
        assertEquals(listOf("Home", "Scenes", "Settings"), fixture.tabs(), "the player's tabs stay under it")
    }

    @Test
    fun aNarrowSettingsTabShowsTheChoicesAndAListOfThePages() = AppFixture(widthDp = 440).use { fixture ->
        fixture.openPage("listening")
        assertTrue(fixture.has("output.playon") && fixture.has("output.setup"))
        assertEquals(listOf("Room setup", "Appearance", "Tools"), listOf("room-setup", "appearance", "tools").map { fixture.node("settings.$it").name })
        fixture.press("settings.room-setup")
        assertTrue(fixture.has("setups.new"))
        fixture.press("page.back")
        fixture.press("settings.appearance")
        assertTrue(fixture.has("appearance.theme.light"))
        fixture.press("page.back")
        fixture.press("settings.tools")
        assertTrue(fixture.has("tools.editor"))
    }

    @Test
    fun theThemeAndTheInkAreChosenOnAppearance() = AppFixture().use { fixture ->
        fixture.openPage("appearance")
        assertEquals(listOf("System", "Light", "Dark"), listOf("auto", "light", "dark").map { fixture.node("appearance.theme.$it").name })
        fixture.press("appearance.theme.dark")
        assertEquals(Appearance.Dark, fixture.app.look.appearance)
        fixture.press("appearance.theme.auto")
        assertEquals(Appearance.Auto, fixture.app.look.appearance)
        fixture.press("appearance.ink.monochrome")
        assertTrue(fixture.app.look.monochrome)
        fixture.press("appearance.ink.color")
        assertFalse(fixture.app.look.monochrome)
    }

    @Test
    fun toolsOpensTheEditorAndHasNoAgentSwitchWithoutAChannel() = AppFixture().use { fixture ->
        fixture.openPage("tools")
        assertFalse(fixture.has("tools.agent"), "this platform has no control channel")
        fixture.press("tools.editor")
        assertTrue(fixture.app.editing)
    }

    @Test
    fun theAgentControlIsASwitchThatSaysWhereItListens() {
        val control = SwitchControl()
        AppFixture(control = control).use { fixture ->
            fixture.openPage("tools")
            fixture.press("tools.agent")
            fixture.until("the port") { control.port != null }
            assertEquals("Listening on 127.0.0.1:${SwitchControl.PortWhenOn}", fixture.said("tools.agent.port"))
            fixture.press("tools.agent")
            assertEquals(null, control.port)
        }
    }

    @Test
    fun nowPlayingInSettingsSaysWhatPlaysAndHasTheTwoChoices() = AppFixture().use { fixture ->
        fixture.openPage("listening")
        assertEquals("Headphones · Automatic", fixture.said("output.line"))
        assertEquals("Play on: This computer", fixture.node("output.playon").name)
        assertEquals("Listening setup: Headphones", fixture.node("output.setup").name)
    }
}
