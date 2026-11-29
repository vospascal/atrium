package atrium.app.ui

import androidx.compose.runtime.Composable

/** A touch screen has no pointer to rest on a control, so there is no tooltip; [Modifier.hinted] still tells VoiceOver. */
@Composable
internal actual fun Hint(text: String?, content: @Composable () -> Unit) = content()
