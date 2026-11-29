package atrium.app.control

import atrium.app.ui.AtriumSize
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * WCAG 2.5.8 asks 24 by 24 dp of whatever is pressed. The editor has controls smaller than that,
 * made so for a dense look, and this holds the list: a control that is pressed and smaller, and
 * not listed in [knownSmall], fails here, so a new one is a choice made on purpose and written
 * down with its reason. The sizes are read from the window's own tree, the one the control
 * channel answers.
 */
class ControlSizeTest {
    /** Id patterns of what is smaller than [AtriumSize.MinimumTarget] today, each with why it is. */
    private val knownSmall: Map<Regex, String> = mapOf(
        Regex("button\\.player") to "the back link is a line of text, 19 dp tall",
        Regex("layers\\.ear\\..*") to "the ear is 22 dp so a layer row stays dense",
        Regex("layers\\.fold\\..*") to "the fold triangle is 14 dp, beside its folder's name",
        Regex("tab\\.(1|10|60|30-s|2-min|10-min)") to "the timeline's speed and zoom are 18 dp text tabs on one line",
        Regex("tab\\.(tracks|analysis|lab|mixer)") to "the bottom panel's tabs are 23.5 dp",
        Regex("button\\.\\d+-.*") to "a voice's row in the tracks is 17 dp, so twelve fit",
        Regex("button\\.play-.*") to "a take's play button, 19 dp tall",
        Regex("radio\\.colour-.*") to "a colour swatch is 20 dp",
        Regex("field\\..*") to "the group field is a line of text; the library's search is 22.5 dp",
        Regex("button\\.(solo|mute|place-apart)(-.*)?(\\.\\d+)?") to "a layer's solo, mute and place-apart chips are 20 dp tall",
        Regex("button\\.") to "the fold arrow of a sound's layers in the tracks, 18 x 13 dp, with no name yet (a gap the README lists)",
    )

    @Test
    fun everyPressedControlIsBigEnoughOrKnownToBeSmall() = AppFixture().use { fixture ->
        val minimum = AtriumSize.MinimumTarget.value.toDouble()
        val small = mutableMapOf<String, String>()
        fun scan(label: String) {
            for (node in fixture.inspect()) {
                val pressed = "click" in node.actions || node.role == "slider"
                if (!pressed || node.role == "pin") continue
                if (node.rect.width >= minimum && node.rect.height >= minimum) continue
                if (knownSmall.keys.none { it.matches(node.id) }) small[node.id] = "${label}: ${node.rect.width} x ${node.rect.height} at ${node.rect.x},${node.rect.y}"
            }
        }
        scan("nothing selected")
        fixture.ask("ui.click", """{"target":"layers.row.rain"}""")
        scan("rain selected")
        fixture.ask("ui.click", """{"target":"tab.library"}""")
        scan("library")
        fixture.app.workspace.bottomTab = atrium.app.editor.BottomTab.Mixer
        scan("mixer")
        assertTrue(small.isEmpty(), "Pressed controls under ${minimum.toInt()} dp that are not in the list: $small")
    }
}
