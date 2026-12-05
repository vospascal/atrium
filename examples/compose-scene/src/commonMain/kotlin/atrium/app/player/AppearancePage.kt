package atrium.app.player

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.dp
import atrium.app.ui.Appearance
import atrium.app.ui.Chip
import atrium.app.ui.Look

/** What the theme is called: Auto follows the system, so that is what it says. */
private val Appearance.label: String
    get() = if (this == Appearance.Auto) "System" else name

/**
 * How the app looks: the theme (the system's, light or dark) and the scene's ink (each sound in its own colour,
 * or one tone). Both are kept between launches. [onBack] is the phone's way back to the Settings list.
 */
@Composable
internal fun AppearancePage(look: Look, wide: Boolean, onBack: () -> Unit) {
    Page("Appearance", wide, onBack) {
        Section("Theme")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Appearance.entries.forEach { entry ->
                Chip(entry.label, selected = entry == look.appearance, id = "appearance.theme.${entry.name.lowercase()}") { look.appearance = entry }
            }
        }

        Section("Scene ink")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Chip("Color", selected = !look.monochrome, id = "appearance.ink.color") { look.monochrome = false }
            Chip("Monochrome", selected = look.monochrome, id = "appearance.ink.monochrome") { look.monochrome = true }
        }
    }
}
