package atrium.app.editor

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import atrium.app.SettingsStore

/**
 * How the editor's panels are laid out: which show, how big each is, and
 * which of the library's folders are open. Kept in [store] and restored at
 * the next launch, the way an editor keeps its workspace. Sizes stay inside
 * sensible limits however far a border is dragged. The Layers panel's
 * folders are kept per scene, and only while the app runs ([layersOf]).
 */
@Stable
internal class Workspace(private val store: SettingsStore) {
    var leftShown by remembered("left.shown", true)
    var rightShown by remembered("right.shown", true)
    var bottomShown by remembered("bottom.shown", true)

    var leftWidth by remembered("left.width", 300.dp, SideLimits)
    var rightWidth by remembered("right.width", 320.dp, SideLimits)
    var bottomHeight by remembered("bottom.height", 360.dp, BottomLimits)

    /** What the bottom panel shows under its timeline. */
    var bottomTab by remembered("bottom.tab", BottomTab.Tracks)

    /** The library's open folders, by their path under the presets' folder; every other one is folded. */
    var libraryOpen by remembered("library.open", emptySet<String>())
        private set

    /** Open the library's folder at [path], or fold it when it is open. */
    fun toggleLibraryFolder(path: String) {
        libraryOpen = if (path in libraryOpen) libraryOpen - path else libraryOpen + path
    }

    /**
     * How the Layers panel shows each scene's folders, by the scene's file: which are folded,
     * which sounds show their layers, and the folders made there that hold nothing yet. It belongs
     * to a scene rather than to the layout, so unlike the rest it is kept only until the app
     * closes, as the tracks keep their folded sounds.
     */
    private val sceneLayers = mutableMapOf<String, LayerTreeState>()

    /** How the Layers panel shows the scene in the file at [scene]; the same each time it is opened again while the app runs. */
    fun layersOf(scene: String): LayerTreeState = sceneLayers.getOrPut(scene) { LayerTreeState() }

    /** Whether any panel shows. */
    val anyShown: Boolean get() = leftShown || rightShown || bottomShown

    /** Hide every panel, or show them all again when none shows: the map alone, as Tab does in a picture editor. */
    fun toggleAll() {
        val show = !anyShown
        leftShown = show
        rightShown = show
        bottomShown = show
    }

    private fun remembered(key: String, default: Boolean) = Stored(
        "$Prefix$key",
        store.read("$Prefix$key")?.toBooleanStrictOrNull() ?: default,
        write = { store.write("$Prefix$key", it.toString()) },
    )

    private fun remembered(key: String, default: BottomTab) = Stored(
        "$Prefix$key",
        store.read("$Prefix$key")?.let { saved -> BottomTab.entries.firstOrNull { it.name == saved } } ?: default,
        write = { store.write("$Prefix$key", it.name) },
    )

    private fun remembered(key: String, default: Set<String>) = Stored(
        "$Prefix$key",
        store.read("$Prefix$key")?.split('\n')?.filter { it.isNotEmpty() }?.toSet() ?: default,
        write = { store.write("$Prefix$key", it.sorted().joinToString("\n")) },
    )

    private fun remembered(key: String, default: Dp, limits: ClosedFloatingPointRange<Float>) = Stored(
        "$Prefix$key",
        (store.read("$Prefix$key")?.toFloatOrNull() ?: default.value).coerceIn(limits).dp,
        write = { store.write("$Prefix$key", it.value.toString()) },
        limit = { it.value.coerceIn(limits).dp },
    )

    private class Stored<T>(val key: String, initial: T, val write: (T) -> Unit, val limit: (T) -> T = { it }) {
        private val state = mutableStateOf(initial)

        operator fun getValue(owner: Any?, property: kotlin.reflect.KProperty<*>): T = state.value

        operator fun setValue(owner: Any?, property: kotlin.reflect.KProperty<*>, value: T) {
            val limited = limit(value)
            if (limited == state.value) return
            state.value = limited
            write(limited)
        }
    }

    companion object {
        private const val Prefix = "editor."
        val SideLimits = 220f..520f
        val BottomLimits = 120f..640f
    }
}
