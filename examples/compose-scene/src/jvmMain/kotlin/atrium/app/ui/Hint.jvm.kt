package atrium.app.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.TooltipArea
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

/** The pointer rests this long on a control before its words appear (ms). */
private const val HintDelayMillis = 400

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal actual fun Hint(text: String?, content: @Composable () -> Unit) {
    if (text == null) {
        content()
        return
    }
    val tokens = AtriumTokens.current
    val shape = RoundedCornerShape(AtriumShape.Control)
    TooltipArea(
        tooltip = {
            Box(Modifier.border(1.dp, tokens.controlOutline, shape).background(tokens.surface, shape).padding(horizontal = 10.dp, vertical = 6.dp)) {
                PaperText(text, AtriumType.Caption)
            }
        },
        modifier = Modifier,
        delayMillis = HintDelayMillis,
        content = content,
    )
}
