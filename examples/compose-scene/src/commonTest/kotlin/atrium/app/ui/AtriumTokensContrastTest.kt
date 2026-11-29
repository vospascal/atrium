package atrium.app.ui

import androidx.compose.ui.graphics.Color
import atrium.app.editor.LayerColors
import atrium.app.ink.parseColor
import kotlin.math.pow
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/**
 * The WCAG contrast of every pair of colours the app draws one on the other, in both themes.
 * A pair is a token drawn over another token (or over the surface); a colour with an alpha is
 * blended over what lies under it first, the way it is painted.
 *
 * What each tier asks, and why:
 * - [Tier.Text] 4.5 : 1, text (WCAG 1.4.3).
 * - [Tier.Control] 3 : 1, what says a control is there, has the keyboard, is selected or marks a
 *   place: outlines, fills, rings, the playhead (WCAG 1.4.11).
 * - [Tier.Hint] 1.4 : 1, a second cue beside a stronger one: a scroll bar at rest (its hover is a
 *   Control), the outline of a hidden panel (the shown one is filled), the rings round the
 *   listener on the map.
 * - [Tier.Faint] 1.2 : 1, what is decorative or disabled and must still be seen to be there:
 *   hairlines, the empty rail of a slider, disabled text. WCAG exempts disabled text from 4.5;
 *   1.2 is what the app had, the least that still reads as present.
 * - [Tier.Shade] 1.03 : 1, a tint that only has to differ from what it lies on: zebra, hover,
 *   active and selected rows, the dialog's veil. Text on each of them is held to 4.5 above.
 */
class AtriumTokensContrastTest {
    private enum class Tier(val minimum: Double) { Text(4.5), Control(3.0), Hint(1.4), Faint(1.2), Shade(1.03) }

    private class ColourPair(val foreground: String, val background: String, val tier: Tier)

    private val pairs: List<ColourPair> = buildList {
        val rows = listOf("surface", "rowZebra", "rowHover", "rowActive", "rowSelected", "overlaySurface")
        for (row in rows) {
            add(ColourPair("text", row, Tier.Text))
            add(ColourPair("textMuted", row, Tier.Text))
        }
        add(ColourPair("textError", "surface", Tier.Text))
        add(ColourPair("textDisabled", "surface", Tier.Faint))
        add(ColourPair("onControlFill", "controlFill", Tier.Text))
        add(ColourPair("onSegment", "segment", Tier.Text))
        add(ColourPair("onSegmentChosen", "segmentChosen", Tier.Text))

        add(ColourPair("controlFill", "surface", Tier.Control))
        add(ColourPair("controlOutline", "surface", Tier.Control))
        add(ColourPair("focusRing", "surface", Tier.Control))
        add(ColourPair("rowSelectedMark", "rowSelected", Tier.Control))
        add(ColourPair("splitterHover", "surface", Tier.Control))
        add(ColourPair("scrollbarThumbHover", "surface", Tier.Control))
        add(ColourPair("playhead", "surface", Tier.Control))
        add(ColourPair("segmentOutline", "surface", Tier.Control))
        add(ColourPair("segmentChosen", "segment", Tier.Control))
        add(ColourPair("monochromeInk", "surface", Tier.Control))
        // The meter's zones are what says how loud a sound is; its number is the second cue.
        for (zone in listOf("meterCalm", "meterLoud", "meterTooLoud")) add(ColourPair(zone, "surface", Tier.Control))

        add(ColourPair("scrollbarThumb", "surface", Tier.Hint))
        add(ColourPair("panelToggleOff", "surface", Tier.Hint))
        add(ColourPair("listenerRing", "surface", Tier.Hint))

        add(ColourPair("divider", "surface", Tier.Faint))
        add(ColourPair("rail", "surface", Tier.Faint))

        for (shade in listOf("rowZebra", "rowHover", "rowActive", "rowSelected", "scrim")) add(ColourPair(shade, "surface", Tier.Shade))
    }

    @Test
    fun everyPairMeetsItsTierInBothThemes() {
        val failures = mutableListOf<String>()
        for ((theme, tokens) in themes) {
            for (pair in pairs) {
                val ratio = ratioOf(tokens, pair)
                if (ratio < pair.tier.minimum) {
                    failures += "$theme: ${pair.foreground} on ${pair.background} is ${format(ratio)} : 1, ${pair.tier} needs ${pair.tier.minimum}"
                }
            }
        }
        assertTrue(failures.isEmpty(), "Pairs below their minimum:\n" + failures.joinToString("\n"))
    }

    /** A colour that is added to the tokens without a pair would never be held to anything. */
    @Test
    fun everyColourOfTheTokensIsInAPair() {
        val inPairs = pairs.flatMap { listOf(it.foreground, it.background) }.toSet()
        val missing = TokenColourNames.filter { it !in inPairs }
        assertTrue(missing.isEmpty(), "Colours in no contrast pair: $missing")
        for (name in inPairs) assertTrue(name in TokenColourNames, "$name is not a colour of the tokens")
    }

    /** The states a person tells apart by shade have to differ: hover from the zebra line, the selected row from both. */
    @Test
    fun rowStatesAreDistinct() {
        for ((theme, tokens) in themes) {
            val shades = listOf("rowZebra", "rowHover", "rowSelected").map { blendedOver(tokens, it, "surface") }
            assertEquals(shades.size, shades.toSet().size, "$theme: a row's states share a shade: $shades")
        }
    }

    @Test
    fun theLightAndDarkInstancesAreTheOnesTheyClaimToBe() {
        assertEquals(false, AtriumTokens.Light.dark)
        assertEquals(true, AtriumTokens.Dark.dark)
        assertTrue(luminanceOf(AtriumTokens.Light.surface) > .5, "light paper is light")
        assertTrue(luminanceOf(AtriumTokens.Dark.surface) < .5, "dark paper is dark")
        assertNotEquals(AtriumTokens.Light.text, AtriumTokens.Dark.text)
    }

    /** Whatever colour a scene gives a sound, black or white written on it reads. */
    @Test
    fun textOnASoundColourReadsOnEverySwatchAndAcrossTheGreys() {
        val sounds = LayerColors.map(::parseColor) + UnknownSoundColor + (0..255 step 5).map { grey -> Color(grey, grey, grey) }
        for (sound in sounds) {
            val ratio = ratioOf(onSoundColor(sound), sound)
            assertTrue(ratio >= Tier.Text.minimum, "on $sound: ${format(ratio)} : 1")
        }
    }

    private val themes = listOf("light" to AtriumTokens.Light, "dark" to AtriumTokens.Dark)

    private fun ratioOf(tokens: AtriumTokens, pair: ColourPair): Double {
        val under = blendedOver(tokens, pair.background, "surface")
        val over = tokens.colour(pair.foreground)
        return ratioOf(blend(over, under), under)
    }

    private fun ratioOf(foreground: Color, background: Color): Double {
        val first = luminanceOf(foreground)
        val second = luminanceOf(background)
        return (maxOf(first, second) + .05) / (minOf(first, second) + .05)
    }

    /** The token [name] as painted over the token [under], which is itself painted over the surface. */
    private fun blendedOver(tokens: AtriumTokens, name: String, under: String): Color {
        val bottom = tokens.colour(under)
        return blend(tokens.colour(name), bottom)
    }

    private fun blend(top: Color, bottom: Color): Color {
        val alpha = top.alpha
        return Color(
            red = top.red * alpha + bottom.red * (1 - alpha),
            green = top.green * alpha + bottom.green * (1 - alpha),
            blue = top.blue * alpha + bottom.blue * (1 - alpha),
        )
    }

    /** WCAG relative luminance: each channel linearised from sRGB, weighted 0.2126, 0.7152 and 0.0722. */
    private fun luminanceOf(color: Color): Double {
        fun linear(channel: Float): Double {
            val value = channel.toDouble()
            return if (value <= 0.04045) value / 12.92 else ((value + 0.055) / 1.055).pow(2.4)
        }
        return 0.2126 * linear(color.red) + 0.7152 * linear(color.green) + 0.0722 * linear(color.blue)
    }

    private fun format(ratio: Double): String = (kotlin.math.round(ratio * 100) / 100).toString()
}

/** Every colour of [AtriumTokens] by name; the source scan holds this list to the colours the class declares. */
internal val TokenColourNames: List<String> = listOf(
    "surface", "text", "textMuted", "textDisabled", "textError", "controlFill", "onControlFill", "controlOutline", "focusRing",
    "divider", "rail", "rowZebra", "rowHover", "rowActive", "rowSelected", "rowSelectedMark", "splitterHover", "scrollbarThumb",
    "scrollbarThumbHover", "scrim", "overlaySurface", "panelToggleOff", "playhead", "segment", "onSegment", "segmentChosen",
    "onSegmentChosen", "segmentOutline", "monochromeInk", "listenerRing", "meterCalm", "meterLoud", "meterTooLoud",
)

internal fun AtriumTokens.colour(name: String): Color = when (name) {
    "surface" -> surface
    "text" -> text
    "textMuted" -> textMuted
    "textDisabled" -> textDisabled
    "textError" -> textError
    "controlFill" -> controlFill
    "onControlFill" -> onControlFill
    "controlOutline" -> controlOutline
    "focusRing" -> focusRing
    "divider" -> divider
    "rail" -> rail
    "rowZebra" -> rowZebra
    "rowHover" -> rowHover
    "rowActive" -> rowActive
    "rowSelected" -> rowSelected
    "rowSelectedMark" -> rowSelectedMark
    "splitterHover" -> splitterHover
    "scrollbarThumb" -> scrollbarThumb
    "scrollbarThumbHover" -> scrollbarThumbHover
    "scrim" -> scrim
    "overlaySurface" -> overlaySurface
    "panelToggleOff" -> panelToggleOff
    "playhead" -> playhead
    "segment" -> segment
    "onSegment" -> onSegment
    "segmentChosen" -> segmentChosen
    "onSegmentChosen" -> onSegmentChosen
    "segmentOutline" -> segmentOutline
    "monochromeInk" -> monochromeInk
    "listenerRing" -> listenerRing
    "meterCalm" -> meterCalm
    "meterLoud" -> meterLoud
    "meterTooLoud" -> meterTooLoud
    else -> error("no colour $name in the tokens")
}
