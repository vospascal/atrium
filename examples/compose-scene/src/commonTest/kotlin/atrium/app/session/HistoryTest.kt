package atrium.app.session

import atrium.engine.EditHistory
import kotlin.test.Test
import kotlin.test.assertEquals
import atrium.app.editor.historyLine

class HistoryTest {
    @Test
    fun theLineHasTheOpenedSceneTheStepsAndWhereItStands() {
        val line = historyLine(EditHistory(listOf("Move robin", "Louder"), listOf("Add frog")))
        assertEquals(listOf("Opened", "Move robin", "Louder", "Add frog"), line.labels)
        assertEquals(2, line.current)
    }
}
