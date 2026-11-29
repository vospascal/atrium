package atrium.app.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription

/*
 * What a control says about itself in words that are not its label: why it cannot be used now (the
 * engine's reason, from `Session.can`), or what it would do ("Undo Sound level · Frogs"). Two
 * readers get it: a person pointing at it, as a tooltip on the desktop, and anything reading the
 * window (a screen reader, a test, `ui.inspect`), as the node's state description.
 */

/**
 * Show [text] beside [content] while the pointer rests on it, on platforms that have a pointer. On
 * iOS there is no tooltip: a long press has no meaning there yet, so the words are only the node's
 * state description, which VoiceOver reads. With null, [content] alone.
 */
@Composable
internal expect fun Hint(text: String?, content: @Composable () -> Unit)

/** The node's state description is [text], where there is one: what [Hint] says, for readers that have no pointer. */
internal fun Modifier.hinted(text: String?): Modifier =
    if (text == null) this else semantics { stateDescription = text }
