package atrium.app.control

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Room setup: the list of listening setups, its rows' menus, and the dialogs for a new setup, a rename and a delete. */
class RoomSetupTest {
    /** Tall enough that the whole editor, which a new setup opens, is drawn. */
    private fun inRoomSetup(block: (AppFixture) -> Unit) = AppFixture(heightDp = 2600).use { fixture ->
        fixture.openPage("room-setup")
        block(fixture)
    }

    private fun AppFixture.names() = app.session.output.setups.map { it.name }

    @Test
    fun theListHasAHeadingANewSetupButtonAndARowForEachSetup() = inRoomSetup { fixture ->
        assertTrue(fixture.inspect().any { it.name == "Listening setups" })
        assertEquals("New setup", fixture.node("setups.new").name)
        assertEquals(listOf("Headphones", "Desk"), fixture.inspect().filter { it.id.startsWith("setups.row.") }.map { it.name })
        assertEquals(true, fixture.node("setups.row.Headphones").state.selected, "the one in use")
        assertEquals("Edit Headphones", fixture.node("setups.edit.Headphones").name)
        assertEquals("More actions for Desk", fixture.node("setups.more.Desk").name)
    }

    @Test
    fun eachRowSaysWhatItIsAndWhichIsInUse() = inRoomSetup { fixture ->
        assertEquals("Headphones · In use", fixture.said("setups.summary.Headphones"))
        assertEquals("Room speakers · 2.0", fixture.said("setups.summary.Desk"))
    }

    @Test
    fun editOpensTheEditorAndItsBackLinkReturnsToTheList() = inRoomSetup { fixture ->
        fixture.press("setups.edit.Desk")
        assertTrue(fixture.has("setup.editor.name") && !fixture.has("setups.new"))
        assertEquals("Desk", fixture.detail("setup.editor.name"))
        fixture.press("setup.editor.back")
        assertTrue(fixture.has("setups.new"), "nothing was changed: no question")
    }

    @Test
    fun theMenuOffersRenameDuplicateAndDelete() = inRoomSetup { fixture ->
        fixture.press("setups.more.Desk")
        fixture.until("the menu") { fixture.has("setups.rename.Desk") }
        assertEquals(listOf("Rename", "Duplicate", "Delete"), listOf("rename", "duplicate", "delete").map { fixture.node("setups.${it}.Desk").name })
        assertTrue(fixture.node("setups.delete.Desk").enabled)
        fixture.press("setups.duplicate.Desk")
        assertEquals(listOf("Headphones", "Desk", "Desk 2"), fixture.names())
        assertTrue(!fixture.has("setups.rename.Desk"), "the menu closes on a choice")
        assertEquals("Room speakers · 2.0", fixture.said("setups.summary.Desk 2"))
        assertEquals("Headphones", fixture.app.session.output.selected.name, "a copy is not chosen")
    }

    /** Delete is not offered for the setup in use, and the row says why in words, not only in a tooltip. */
    @Test
    fun deleteIsRefusedForTheSetupInUseWithTheReason() = inRoomSetup { fixture ->
        fixture.press("setups.more.Headphones")
        fixture.until("the menu") { fixture.has("setups.delete.Headphones") }
        val delete = fixture.node("setups.delete.Headphones")
        assertTrue(!delete.enabled)
        assertEquals("Headphones is in use: choose another setup first.", delete.state.detail)
        fixture.press("setups.delete.Headphones")
        assertTrue(!fixture.has("setups.delete-ask.question"), "pressing it asks nothing")
        assertEquals(listOf("Headphones", "Desk"), fixture.names())
    }

    @Test
    fun deletingAnotherSetupAsksFirstAndCanBeCancelled() = inRoomSetup { fixture ->
        fixture.press("setups.more.Desk")
        fixture.until("the menu") { fixture.has("setups.delete.Desk") }
        fixture.press("setups.delete.Desk")
        assertEquals("Delete Desk?", fixture.said("setups.delete-ask.question"))
        fixture.press("setups.delete-ask.cancel")
        assertEquals(listOf("Headphones", "Desk"), fixture.names())
        fixture.press("setups.more.Desk")
        fixture.until("the menu") { fixture.has("setups.delete.Desk") }
        fixture.press("setups.delete.Desk")
        fixture.press("setups.delete-ask.confirm")
        assertEquals(listOf("Headphones"), fixture.names())
        assertTrue(!fixture.has("setups.row.Desk"))
    }

    @Test
    fun renameCallsTheSetupSomethingElseUnlessTheNameIsTaken() = inRoomSetup { fixture ->
        fixture.press("setups.more.Desk")
        fixture.until("the menu") { fixture.has("setups.rename.Desk") }
        fixture.press("setups.rename.Desk")
        assertEquals("Desk", fixture.detail("setups.rename.name"))
        fixture.replaceText("setups.rename.name", "Headphones")
        fixture.press("setups.rename.confirm")
        assertEquals("Another setup is called Headphones.", fixture.said("setups.rename.failure"))
        assertEquals(listOf("Headphones", "Desk"), fixture.names())
        fixture.replaceText("setups.rename.name", "Study")
        fixture.press("setups.rename.confirm")
        assertEquals(listOf("Headphones", "Study"), fixture.names())
        assertTrue(!fixture.has("setups.rename.name"), "the dialog closes")
        assertTrue(fixture.has("setups.row.Study"))
    }

    /** New setup asks headphones or room speakers and a name, then opens the editor on it; nothing is kept until Save. */
    @Test
    fun aNewSetupAsksForItsKindAndNameThenOpensTheEditor() = inRoomSetup { fixture ->
        fixture.press("setups.new")
        assertEquals("Living room", fixture.detail("setups.new.name"), "room speakers are the usual")
        assertEquals(true, fixture.node("setups.new.speakers").state.selected)
        fixture.press("setups.new.headphones")
        assertEquals("Headphones 2", fixture.detail("setups.new.name"), "a free name of its kind, since Headphones is taken")
        fixture.press("setups.new.speakers")
        fixture.replaceText("setups.new.name", "Lounge")
        fixture.press("setups.new.create")
        assertTrue(fixture.has("setup.editor.name"))
        assertEquals("Lounge", fixture.detail("setup.editor.name"))
        assertEquals(true, fixture.node("setup.editor.mode.stereo").state.selected)
        assertEquals(listOf("Headphones", "Desk"), fixture.names(), "not kept until Save")
        fixture.press("setup.editor.save")
        fixture.until("kept") { fixture.names() == listOf("Headphones", "Desk", "Lounge") }
        assertTrue(fixture.has("setups.row.Lounge"), "back in the list")
    }

    @Test
    fun aNewSetupWithATakenNameIsRefusedInTheDialog() = inRoomSetup { fixture ->
        fixture.press("setups.new")
        fixture.replaceText("setups.new.name", "Desk")
        fixture.press("setups.new.create")
        assertEquals("Another setup is called Desk.", fixture.said("setups.new.failure"))
        fixture.replaceText("setups.new.name", "")
        fixture.press("setups.new.create")
        assertEquals("Name the setup.", fixture.said("setups.new.failure"))
        fixture.press("setups.new.cancel")
        assertTrue(!fixture.has("setups.new.name"))
        assertEquals(listOf("Headphones", "Desk"), fixture.names())
    }
}
