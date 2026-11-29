package atrium.app.ui

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Reads the app's source to hold the rule the contrast test cannot: colours, type sizes and
 * corner radii are written in [AtriumTokens]'s file and nowhere else. A colour written in a panel
 * is a colour no contrast test has seen. A sound's own colour is exempt: it is data from the
 * scene, and its swatches live in `Identity.kt` as `#rrggbb` text.
 */
class TokenSourceTest {
    private val tokensFile = "AtriumTokens.kt"
    private val swatchFile = "Identity.kt"

    private val sources: List<File> =
        listOf("commonMain", "jvmMain", "iosMain").flatMap { set ->
            File("examples/compose-scene/src/$set/kotlin").walkTopDown().filter { it.isFile && it.extension == "kt" }.toList()
        }

    private fun hits(pattern: Regex, except: Set<String> = setOf(tokensFile)): List<String> =
        sources.filter { it.name !in except }.flatMap { file ->
            file.readLines().mapIndexedNotNull { index, line ->
                val code = line.substringBefore("//")
                if (pattern.containsMatchIn(code) && !code.trimStart().startsWith("*")) "${file.name}:${index + 1}: ${line.trim()}" else null
            }
        }

    @Test
    fun theSourceIsFound() {
        assertTrue(sources.any { it.name == tokensFile }, "run from the repository root: $sources")
    }

    @Test
    fun noColourIsWrittenOutsideTheTokens() {
        val colourLiteral = Regex("""Color\(0x[0-9A-Fa-f]{6,8}[),]|Color\.(Black|White|Red|Green|Blue|Gray|DarkGray|LightGray|Yellow|Cyan|Magenta)\b""")
        val found = hits(colourLiteral)
        assertTrue(found.isEmpty(), "Colour literals outside $tokensFile:\n" + found.joinToString("\n"))
    }

    @Test
    fun noColourIsWrittenAsHexTextExceptTheSoundSwatches() {
        val hexText = Regex(""""#[0-9A-Fa-f]{6}"""")
        val found = hits(hexText, except = setOf(tokensFile, swatchFile))
        assertTrue(found.isEmpty(), "Hex colours outside $tokensFile and $swatchFile:\n" + found.joinToString("\n"))
    }

    @Test
    fun noTypeSizeIsWrittenAsANumber() {
        val found = hits(Regex("""\b\d+(\.\d+)?\.sp\b"""))
        assertTrue(found.isEmpty(), "Type sizes outside $tokensFile, use AtriumType:\n" + found.joinToString("\n"))
    }

    @Test
    fun noCornerRadiusIsWrittenAsANumber() {
        val found = hits(Regex("""RoundedCornerShape\(\d"""))
        assertTrue(found.isEmpty(), "Corner radii outside $tokensFile, use AtriumShape:\n" + found.joinToString("\n"))
    }

    /** The colours the class declares are the colours the contrast test names, no more and no fewer. */
    @Test
    fun theContrastTestNamesEveryColourOfTheTokens() {
        val declared = File("examples/compose-scene/src/commonMain/kotlin/atrium/app/ui/$tokensFile").readLines()
            .takeWhile { !it.contains("companion object") }
            .mapNotNull { Regex("""^\s+val (\w+): Color,""").find(it)?.groupValues?.get(1) }
        assertEquals(declared.sorted(), TokenColourNames.sorted())
    }
}
