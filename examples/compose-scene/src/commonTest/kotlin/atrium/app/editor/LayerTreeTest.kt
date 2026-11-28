package atrium.app.editor

import atrium.app.session.LayerMix
import atrium.engine.SourceSignal
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class LayerTreeTest {
    /** A sound as the tree needs it: its id, its group text and how many layers it has. */
    private data class Sound(val id: String, val group: String?, val layers: Int = 0)

    private val wind = Sound("wind", "Weather")
    private val robin = Sound("robin", "Creatures/Birds")
    private val rain = Sound("rain", "Weather/Rain", layers = 2)
    private val drum = Sound("drum", null)
    private val heavy = Sound("heavy", " Weather / Rain//Heavy ")
    private val frog = Sound("frog", "Creatures")
    private val scene = listOf(wind, robin, rain, drum, heavy, frog)

    private fun tree(sounds: List<Sound> = scene, made: List<List<String>> = emptyList()) = layerTree(sounds, { it.group }, made)

    private fun ids(folder: LayerFolder<Sound>?) = folder?.sounds?.map { it.id }

    /** What each child of [folder] is, in order: a sound by its id, a folder by its name in brackets. */
    private fun children(folder: LayerFolder<Sound>?) = folder?.children?.map {
        when (it) {
            is LayerSound -> it.sound.id
            is LayerFolder -> "[${it.name}]"
        }
    }

    private fun lines(lines: List<LayerLine<Sound>>) = lines.map { line ->
        val text = when (line) {
            is FolderLine -> "[${line.folder.name}]" + if (line.folded) " ${line.folder.sounds.size}" else ""
            is SoundLine -> line.sound.id + when (line.open) {
                true -> " ▾"
                false -> " ▸"
                null -> ""
            }
            is SoundLayerLine -> "${line.sound.id}#${line.index}"
            is EmptyFolderLine -> "(empty)"
        }
        "  ".repeat(line.depth) + text
    }

    @Test
    fun aGroupIsReadAsAPathOfFolders() {
        assertEquals(listOf("Weather", "Rain"), folderPath("Weather//Rain "))
        assertEquals(listOf("Weather", "Rain", "Heavy"), folderPath(" Weather / Rain//Heavy "))
        assertEquals(listOf("Weather"), folderPath("Weather"))
        assertEquals(emptyList(), folderPath(null))
        assertEquals(emptyList(), folderPath(" / "), "only slashes and spaces is no folder")
        assertEquals("Weather/Rain", groupFor(listOf("Weather", "Rain")))
        assertNull(groupFor(emptyList()), "no folder is no group")
    }

    /** Folders nest as deep as the paths go, and each stands where its first sound, at any depth, stands in the scene. */
    @Test
    fun foldersNestInTheOrderOfTheScene() {
        val tree = tree()
        assertEquals(listOf("[Weather]", "[Creatures]", "[Other]"), children(tree))
        assertEquals(listOf("wind", "[Rain]"), children(tree.folderAt(listOf("Weather"))))
        assertEquals(listOf("rain", "[Heavy]"), children(tree.folderAt(listOf("Weather", "Rain"))))
        assertEquals(listOf("heavy"), children(tree.folderAt(listOf("Weather", "Rain", "Heavy"))), "the spaces and the empty piece are dropped")
        assertEquals(listOf("[Birds]", "frog"), children(tree.folderAt(listOf("Creatures"))), "Birds comes first: robin stands before frog")
        assertEquals(listOf("wind", "rain", "heavy"), ids(tree.folderAt(listOf("Weather"))), "a folder holds everything under it")
        val deepFirst = tree(listOf(Sound("a", "X/Y"), Sound("b", "Z"), Sound("c", "X")))
        assertEquals(listOf("[X]", "[Z]"), children(deepFirst), "X stands where a, deep inside it, stands")
    }

    /** A folder made in the app stands empty at the end of its parent; once a sound is in it, it is like any other. */
    @Test
    fun aMadeFolderIsEmptyAtTheEndOfItsParent() {
        val tree = tree(made = listOf(listOf("Weather", "New folder"), listOf("Creatures", "Birds"), listOf("Empty")))
        assertEquals(listOf("wind", "[Rain]", "[New folder]"), children(tree.folderAt(listOf("Weather"))))
        assertEquals(listOf("[Birds]", "frog"), children(tree.folderAt(listOf("Creatures"))), "a made folder that holds sounds is not shown twice")
        assertEquals(listOf("[Weather]", "[Creatures]", "[Other]", "[Empty]"), children(tree))
    }

    @Test
    fun foldedFoldersHideWhatTheyHoldAndSayHowMany() {
        val shown = layerLines(tree(made = listOf(listOf("Creatures", "Bats"))), folded = setOf("Weather/Rain", ""), openSounds = emptySet(), { it.id }, { it.layers })
        assertEquals(
            listOf(
                "[Weather]",
                "  wind",
                "  [Rain] 2",
                "[Creatures]",
                "  [Birds]",
                "    robin",
                "  frog",
                "  [Bats]",
                "    (empty)",
                "[Other] 1",
            ),
            lines(shown),
        )
    }

    /** A sound with layers unfolds to them, one step further in; a sound of one stream has no triangle. */
    @Test
    fun aSoundUnfoldsToItsLayers() {
        val shown = layerLines(tree(), folded = setOf("Creatures", ""), openSounds = setOf("rain"), { it.id }, { it.layers })
        assertEquals(
            listOf("[Weather]", "  wind", "  [Rain]", "    rain ▾", "      rain#0", "      rain#1", "    [Heavy]", "      heavy", "[Creatures] 2", "[Other] 1"),
            lines(shown),
        )
        val closed = layerLines(tree(), folded = emptySet(), openSounds = emptySet(), { it.id }, { it.layers })
        assertTrue("    rain ▸" in lines(closed))
    }

    /** Every line of a folder takes a drop into that folder: its heading, its sounds, their layers and its note. */
    @Test
    fun aLineTakesADropIntoItsFolder() {
        val shown = layerLines(tree(made = listOf(listOf("Empty"))), emptySet(), setOf("rain"), { it.id }, { it.layers })
        assertEquals(listOf("Weather", "Rain"), shown.first { it is SoundLayerLine }.dropInto.path)
        assertEquals(listOf("Weather", "Rain", "Heavy"), shown.first { it is FolderLine && it.folder.name == "Heavy" }.dropInto.path)
        assertEquals(listOf("Weather", "Rain", "Heavy"), shown.first { it is SoundLine && it.sound == heavy }.dropInto.path)
        assertEquals(listOf("Empty"), shown.single { it is EmptyFolderLine }.dropInto.path)
        assertTrue(shown.first { it is SoundLine && it.sound == drum }.dropInto.other)
    }

    /** A click on a folder selects every sound under it, subfolders too; with Shift or ⌘ it adds them, or takes them out when all are in. */
    @Test
    fun clickingAFolderSelectsItsWholeBranch() {
        val weather = ids(tree().folderAt(listOf("Weather")))!!
        assertEquals(Selection(setOf("wind", "rain", "heavy")), Selection(setOf("frog")).clickedFolder(weather, adding = false))
        val added = Selection(setOf("frog")).clickedFolder(weather, adding = true)
        assertEquals(Selection(setOf("frog", "wind", "rain", "heavy")), added)
        assertEquals(Selection(setOf("frog")), added.clickedFolder(weather, adding = true), "all in: a second click takes them out")
        assertEquals(Selection(setOf("wind", "rain", "heavy")), Selection(setOf(ListenerId)).clickedFolder(weather, adding = true), "the listener is only ever selected alone")
        assertEquals(Selection(), Selection(setOf("frog")).clickedFolder(emptyList(), adding = false), "an empty folder selects nothing")
        assertTrue(added.holdsAll(weather))
        assertTrue(!Selection(setOf("wind", "rain")).holdsAll(weather), "a folder shows selected only when all of it is")
        assertTrue(!Selection().holdsAll(emptyList()), "an empty folder is not selected by selecting nothing")
    }

    /** A folder's ear mutes everything under it, and brings it all back. */
    @Test
    fun aFoldersEarMutesItsWholeBranch() {
        val weather = ids(tree().folderAt(listOf("Weather")))!!
        val muted = LayerMix().toggleMuteAll(weather)
        assertEquals(listOf("wind", "rain", "heavy"), scene.map { it.id }.filter(muted::silences))
        assertEquals(emptyList(), scene.map { it.id }.filter(muted.toggleMuteAll(weather)::silences))
    }

    /** Moving Rain into Creatures takes Heavy with it; the top level takes it out of Weather. */
    @Test
    fun aFolderDroppedIntoAnotherTakesItsBranch() {
        val into = folderDropped(listOf("Weather", "Rain"), listOf("Creatures"))!!
        assertEquals(
            listOf("rain" to "Creatures/Rain", "heavy" to "Creatures/Rain/Heavy"),
            regrouped(scene, { it.group }, into).map { (sound, group) -> sound.id to group },
        )
        val top = folderDropped(listOf("Weather", "Rain"), emptyList())!!
        assertEquals(listOf("rain" to "Rain", "heavy" to "Rain/Heavy"), regrouped(scene, { it.group }, top).map { (sound, group) -> sound.id to group })
    }

    @Test
    fun aFolderCannotGoIntoItselfOrWhatItHolds() {
        assertNull(folderDropped(listOf("Weather"), listOf("Weather")), "into itself")
        assertNull(folderDropped(listOf("Weather"), listOf("Weather", "Rain", "Heavy")), "into its own descendant")
        assertNull(folderDropped(listOf("Weather", "Rain"), listOf("Weather")), "into the folder it is in: nothing changes")
        assertNull(folderDropped(listOf("Weather"), emptyList()), "a top folder to the top: nothing changes")
        assertEquals(FolderMove(listOf("Weather"), listOf("Weatherly", "Weather")), folderDropped(listOf("Weather"), listOf("Weatherly")), "a name that starts the same is another folder")
    }

    /** Renaming a folder in the middle of a path changes that piece for every sound under it. */
    @Test
    fun renamingAFolderRewritesThatPieceOfEveryPathUnderIt() {
        val sky = folderRenamed(listOf("Weather"), "Sky")!!
        assertEquals(
            listOf("wind" to "Sky", "rain" to "Sky/Rain", "heavy" to "Sky/Rain/Heavy"),
            regrouped(scene, { it.group }, sky).map { (sound, group) -> sound.id to group },
        )
        val drizzle = folderRenamed(listOf("Weather", "Rain"), " Drizzle ")!!
        assertEquals(listOf("rain" to "Weather/Drizzle", "heavy" to "Weather/Drizzle/Heavy"), regrouped(scene, { it.group }, drizzle).map { (sound, group) -> sound.id to group })
        assertNull(folderRenamed(listOf("Weather"), "Weather"), "the name it has changes nothing")
    }

    /** Renaming to a name a folder beside it has puts them together. */
    @Test
    fun renamingToASiblingsNameMerges() {
        val merged = folderRenamed(listOf("Creatures", "Birds"), "Frogs")!!
        val sounds = listOf(robin, Sound("tree frog", "Creatures/Frogs"))
        val after = sounds.map { sound -> regrouped(sounds, { it.group }, merged).toMap()[sound] ?: sound.group }
        assertEquals(listOf("Creatures/Frogs", "Creatures/Frogs"), after)
        assertEquals(listOf("[Frogs]"), children(tree(listOf(Sound("robin", after[0]), Sound("tree frog", after[1]))).folderAt(listOf("Creatures"))))
    }

    /** An empty name lets go of the folder: what it holds goes up a level, and at the top into no folder. */
    @Test
    fun anEmptyNameLetsGoOfTheFolder() {
        val rain = folderRenamed(listOf("Weather", "Rain"), " ")!!
        assertEquals(listOf("rain" to "Weather", "heavy" to "Weather/Heavy"), regrouped(scene, { it.group }, rain).map { (sound, group) -> sound.id to group })
        val weather = folderRenamed(listOf("Weather"), "")!!
        assertEquals(listOf("wind" to null, "rain" to "Rain", "heavy" to "Rain/Heavy"), regrouped(scene, { it.group }, weather).map { (sound, group) -> sound.id to group })
    }

    @Test
    fun aNameWithASlashOrOtherAtTheTopIsRefused() {
        assertEquals("A folder's name cannot hold “/”.", folderNameRefusal(listOf("Weather"), "Sky/Rain"))
        assertNull(folderRenamed(listOf("Weather"), "Sky/Rain"))
        assertEquals("“Other” is for the sounds in no folder.", folderNameRefusal(listOf("Weather"), "Other"))
        assertNull(folderNameRefusal(listOf("Weather", "Rain"), "Other"), "inside a folder, Other is a name like any")
        assertNull(folderNameRefusal(listOf("Weather"), "Sky"))
    }

    /** A sound let go over a folder takes its whole path; over no folder its group is cleared; one already there is left alone. */
    @Test
    fun aDroppedSoundTakesTheFoldersPath() {
        assertEquals(listOf(wind to "Weather/Rain/Heavy"), droppedInto(listOf(wind, heavy), { it.group }, listOf("Weather", "Rain", "Heavy")))
        assertEquals(listOf(wind to null), droppedInto(listOf(wind), { it.group }, emptyList()))
        assertEquals(emptyList(), droppedInto(listOf(drum), { it.group }, emptyList()))
    }

    /** Folders made in the app, the folded ones and the one last clicked go with a move. */
    @Test
    fun whatTheAppKeepsOfAFolderGoesWithIt() {
        val move = folderRenamed(listOf("Weather"), "Sky")!!
        assertEquals(listOf(listOf("Sky", "New folder"), listOf("Empty")), movedFolders(listOf(listOf("Weather", "New folder"), listOf("Empty")), move))
        assertEquals(listOf(listOf("Rain")), movedFolders(listOf(listOf("Weather"), listOf("Weather", "Rain"), listOf("Rain")), folderRenamed(listOf("Weather"), "")!!), "none at the top, none twice")
        val state = LayerTreeState()
        state.toggleFolded("Weather/Rain")
        state.toggleFolded("")
        state.clicked = listOf("Weather", "Rain", "Heavy")
        state.moved(move)
        assertEquals(setOf("Sky/Rain", ""), state.folded)
        assertEquals(listOf("Sky", "Rain", "Heavy"), state.clicked)
    }

    /** New folder goes in the folder last clicked while its sounds are still what is selected, else at the top, numbered past its neighbours. */
    @Test
    fun aNewFolderGoesInTheChosenFolder() {
        val tree = tree(made = listOf(listOf("Weather", "New folder")))
        val weather = Selection(setOf("wind", "rain", "heavy"))
        assertEquals(listOf("Weather"), newFolderParent(tree, listOf("Weather"), weather) { it.id })
        assertEquals(emptyList(), newFolderParent(tree, listOf("Weather"), Selection(setOf("wind"))) { it.id }, "the selection changed since")
        assertEquals(emptyList(), newFolderParent(tree, null, weather) { it.id })
        assertEquals(listOf("Weather", "New folder"), newFolderParent(tree, listOf("Weather", "New folder"), Selection()) { it.id }, "an empty folder, with nothing selected")
        assertEquals(listOf("Weather", "New folder 2"), newFolderPath(tree, listOf("Weather")))
        assertEquals(listOf("New folder"), newFolderPath(tree, emptyList()))
        val state = LayerTreeState()
        state.toggleFolded("Weather")
        state.make(listOf("Weather", "Rain", "New folder"))
        assertEquals(emptySet(), state.folded, "the folders around a new one open")
        assertEquals(listOf("Weather", "Rain", "New folder"), state.renaming, "its name is ready to be typed")
    }

    @Test
    fun aDragSaysWhereItWouldLand() {
        val tree = tree()
        val rain = tree.folderAt(listOf("Weather", "Rain"))
        val sounds = LayerDrag.Sounds(listOf("wind"), "wind")
        assertEquals("wind", dropLabel(sounds, null))
        assertEquals("Into Rain", dropLabel(sounds, rain))
        assertEquals("Out of every folder", dropLabel(sounds, tree))
        val weather = LayerDrag.Folder(listOf("Weather"))
        assertEquals("Not into itself", dropLabel(weather, rain))
        assertEquals("Into Creatures", dropLabel(weather, tree.folderAt(listOf("Creatures"))))
        assertEquals("Weather", dropLabel(weather, tree), "a top folder over the top level stays where it is")
        assertEquals("To the top level", dropLabel(LayerDrag.Folder(listOf("Weather", "Rain")), tree))
    }

    /** A layer's meter is its live level on the tracks' scale, and nothing while its sound is silent. */
    @Test
    fun aLayersMeterFollowsItsLevel() {
        val signal = SourceSignal(1f, .5f, .5f, listOf(1f, .1f, 0f))
        val meters = layerMeters(3, signal, silent = false)
        assertEquals(1f, meters[0])
        assertEquals((-20f + 36f) / 36f, meters[1], 1e-4f)
        assertEquals(0f, meters[2])
        assertEquals(listOf(0f, 0f, 0f), layerMeters(3, signal, silent = true))
        assertEquals(listOf(0f, 0f), layerMeters(2, null, silent = false), "no report, no level")
    }
}
