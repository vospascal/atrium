package atrium.app.editor

import atrium.engine.Position
import kotlin.test.Test
import kotlin.test.assertEquals

class SoundLayersTest {
    /** A layer's fader runs evenly in dB from −60 to +12, 0 dB five sixths along, and sets half dBs. */
    @Test
    fun aLayersFaderRunsInDecibels() {
        assertEquals(0f, layerFader(-60f))
        assertEquals(1f, layerFader(12f))
        assertEquals(60f / 72f, layerFader(0f), 1e-6f)
        assertEquals(0f, layerLevelAt(layerFader(0f)))
        assertEquals(-6f, layerLevelAt(layerFader(-6.1f)))
        assertEquals(12f, layerLevelAt(2f), "kept on the track")
    }

    @Test
    fun aLayersLevelReadsAsDecibels() {
        assertEquals("0 dB", layerLevelLabel(0f))
        assertEquals("−6 dB", layerLevelLabel(-6f))
        assertEquals("+3.5 dB", layerLevelLabel(3.5f))
    }

    /** Where a placed layer is from its sound, in the words the inspector uses. */
    @Test
    fun aLayersPlaceReadsFromItsSound() {
        assertEquals("2.1 m W · 0.6 m up", placeInShort(Position(-2.06f, -.5f, .6f)))
        assertEquals("1.5 m up", placeInShort(Position(0f, 0f, 1.5f)))
        assertEquals("1.0 m E · 0.3 m down", placeInShort(Position(1f, 0f, -.3f)))
        assertEquals("On its sound", placeInShort(Position(.01f, 0f, 0f)))
        assertEquals("Over its sound", fromItsSound(Position(0f, 0f, 1.5f)))
        assertEquals("1.0 m · 90° E of its sound", fromItsSound(Position(1f, 0f, 0f)))
        assertEquals("1.5 m above its sound", heightFromItsSound(1.5f))
        assertEquals("0.6 m below its sound", heightFromItsSound(-.6f))
        assertEquals("At its sound's height", heightFromItsSound(.01f))
    }
}
