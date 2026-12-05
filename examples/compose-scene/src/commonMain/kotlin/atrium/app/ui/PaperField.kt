package atrium.app.ui

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp

/**
 * A line of text to type on paper, in a thin frame. Anything reading the window gets it as a field
 * called [name] (what it is for, so the text typed is told apart from it) and, where it is
 * given, with the id [id] a script comes back to. [onDone] is the Return key.
 */
@Composable
internal fun PaperField(
    value: String,
    onValueChange: (String) -> Unit,
    name: String,
    modifier: Modifier = Modifier,
    id: String? = null,
    keyboardType: KeyboardType = KeyboardType.Text,
    onDone: () -> Unit = {},
) {
    val tokens = AtriumTokens.current
    BasicTextField(
        value,
        onValueChange = onValueChange,
        singleLine = true,
        textStyle = TextStyle(color = tokens.text, fontSize = AtriumType.Body),
        cursorBrush = SolidColor(tokens.text),
        keyboardOptions = KeyboardOptions(keyboardType = keyboardType, imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { onDone() }),
        modifier = modifier
            .node(id = id, name = name)
            .border(1.dp, tokens.text, RoundedCornerShape(AtriumShape.Control))
            .padding(horizontal = 10.dp, vertical = 8.dp),
    )
}
