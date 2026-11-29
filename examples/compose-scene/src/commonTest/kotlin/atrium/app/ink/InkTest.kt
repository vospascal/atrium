package atrium.app.ink

import atrium.engine.SceneKind
import atrium.engine.ChannelMode
import atrium.engine.Bout
import atrium.engine.EmitterKind
import atrium.engine.HeadTrackingStatus
import atrium.engine.Output
import atrium.engine.Position
import atrium.engine.RenderMode
import atrium.engine.SceneDescription
import atrium.engine.SceneFile
import atrium.engine.SoundLayer
import atrium.engine.SoundSummary
import atrium.engine.SourceDescription
import atrium.engine.SourceSignal
import atrium.engine.SourceTelemetry
import atrium.engine.Take
import atrium.engine.Telemetry
import kotlin.math.PI
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import atrium.app.Point

class InkTest {
    private val listener = Position(30f, 30f, 1.2f)

    private fun scene(vararg offsets: Position) = SceneFile(
        name = "test",
        path = "scenes/test.yaml",
        title = "Test",
        kind = SceneKind.NATURE,
        savedByEditor = false,
        sounds = offsets.mapIndexed { index, offset -> SoundSummary("Sound $index", "#26c6da", offset) },
    )

    private fun description(
        count: Int,
        spl: Float = 65f,
        kind: EmitterKind = EmitterKind.OBJECT,
        beam: Float? = null,
    ) = SceneDescription(
        kind = SceneKind.NATURE,
        space = "environments/meadow.yaml",
        width = 60f,
        depth = 60f,
        temperatureC = 20f,
        humidityPct = 50f,
        listener = listener,
        sources = List(count) { SourceDescription("sound-$it", it.toUShort(), 360f, -60f, "Sound $it", null, "#26c6da", listener, spl, 1f, kind, beam, 0f, 360f, Position(1f, 0f, 0f), listOf(Take("Take", 1f)), null, true, Bout(1u, 1u), emptyList(), emptyList(), false, false) },
        speakers = emptyList(),
    )

    private fun heard(at: Position, gainDb: Float, muted: Boolean = false, signal: SourceSignal? = null) = Telemetry(
        sources = listOf(SourceTelemetry("sound-0", 0u, at, gainDb, muted, Position(1f, 0f, 0f), signal, 0u, 0f, 0f)),
        peaksDb = listOf(-20f, -20f),
        output = Output(RenderMode.HRTF, ChannelMode.STEREO),
        channelsInUse = emptyList(),
        volume = 1f,
        listenerFacing = Position(1f, 0f, 0f),
        headTracking = HeadTrackingStatus.OFF,
    )

    private fun close(expected: Float, actual: Float) =
        assertTrue(kotlin.math.abs(expected - actual) < 1e-4f, "expected $expected, got $actual")

    private fun closeTo(expected: Point, actual: Point) {
        close(expected.x, actual.x)
        close(expected.y, actual.y)
        close(expected.z, actual.z)
    }

    /**
     * A sound added from the library is in the engine's description and not in
     * the scene file. It gets a plume like the others, in its own color.
     */
    @Test
    fun aSoundAddedWhilePlayingGetsAPlume() {
        val file = scene(Position(10f, 0f, 0f))
        assertEquals(1, plumesFor(file, null, null).size)
        val plumes = plumesFor(file, description(2), null)
        assertEquals(2, plumes.size)
        assertEquals(parseColor("#26c6da"), plumes[1].color)
    }

    /**
     * After a sound is removed the scene's list has a gap in its voices. Each plume
     * still follows its own sound, not the one at the same place in the list.
     */
    @Test
    fun aPlumeFollowsItsOwnSoundAfterAnotherWasRemoved() {
        val three = description(3)
        val left = three.copy(sources = three.sources.filter { it.slot != 1.toUShort() })
        val west = Position(listener.x - 8f, listener.y, 0f)
        val live = heard(west, gainDb = 0f).let { it.copy(sources = it.sources.map { source -> source.copy(sound = "sound-2", slot = 2u) }) }
        val plumes = plumesFor(scene(Position(10f, 0f, 0f)), left, live)
        assertEquals(2, plumes.size)
        assertEquals(0f, plumes[0].strength, "sound-0 is not in the telemetry")
        assertTrue(plumes[1].strength > 0f, "the second sound left is sound-2")
        close(PI.toFloat(), kotlin.math.abs(plumes[1].direction))
    }

    @Test
    fun inkFlowsTowardTheSoundBeforeItPlays() {
        val plumes = plumesFor(scene(Position(10f, 0f, 0f), Position(0f, 10f, 0f)), null, null)
        close(0f, plumes[0].direction)
        close((-PI / 2).toFloat(), plumes[1].direction)
        assertTrue(plumes.all { it.strength == RestingStrength })
    }

    @Test
    fun whilePlayingInkFollowsWhereTheSoundIsNow() {
        val west = Position(listener.x - 8f, listener.y, 0f)
        val plume = plumesFor(scene(Position(10f, 0f, 0f)), description(1), heard(west, gainDb = -10f)).single()
        close(PI.toFloat(), kotlin.math.abs(plume.direction))
    }

    @Test
    fun louderSoundsAreDenserInk() {
        val at = Position(listener.x + 10f, listener.y, 0f)
        val sounds = scene(Position(10f, 0f, 0f))
        val loud = plumesFor(sounds, description(1), heard(at, gainDb = 0f)).single()
        val quiet = plumesFor(sounds, description(1), heard(at, gainDb = -30f)).single()
        val inaudible = plumesFor(sounds, description(1), heard(at, gainDb = -120f)).single()
        assertEquals(1f, loud.strength)
        assertTrue(quiet.strength < loud.strength && quiet.strength > inaudible.strength)
        assertTrue(inaudible.strength > 0f, "an inaudible sound stays a faint trace, not a hole")
    }

    @Test
    fun audioLevelAndFrequencyDriveEachZenMode() {
        val sounds = scene(Position(10f, 0f, 0f))
        fun plume(level: Float, lowShare: Float, highShare: Float, gainDb: Float = 0f, muted: Boolean = false) = plumesFor(
            sounds, description(1, spl = 50f),
            heard(listener, gainDb, muted, SourceSignal(level, lowShare, highShare, listOf(level))),
        ).single()

        val low = plume(1f, .95f, .02f)
        val high = plume(1f, .02f, .95f)
        val mids = plume(1f, 0f, 0f)
        val quiet = plume(.2f, .95f, .02f)
        val distant = plume(1f, .95f, .02f, gainDb = -15f)
        val zen = InkLayer.Cover.band
        close(2f / 3f, low.forBand(zen).strength)
        close(low.forBand(zen).strength, high.forBand(zen).strength)

        for (style in InkStyle.entries.filter { it.layers.size == 2 }) {
            val (wash, detail) = style.layers.map { it.band }
            assertTrue(low.forBand(wash).strength > low.forBand(detail).strength, "$style bass")
            assertTrue(high.forBand(detail).strength > high.forBand(wash).strength, "$style treble")
            close(mids.forBand(wash).strength, mids.forBand(detail).strength)
        }
        for (style in InkStyle.entries) {
            for (layer in style.layers) {
                val band = layer.band
                assertTrue(quiet.forBand(band).strength < low.forBand(band).strength, "$layer level")
                assertTrue(distant.forBand(band).strength < low.forBand(band).strength, "$layer attenuation")
                assertEquals(0f, plume(0f, 0f, 0f).forBand(band).strength, "$layer silence")
                assertEquals(0f, plume(1f, .95f, .02f, muted = true).forBand(band).strength, "$layer mute")
            }
        }
    }

    @Test
    fun aMutedSoundLeavesNoInk() {
        val at = Position(listener.x + 10f, listener.y, 0f)
        val plume = plumesFor(scene(Position(10f, 0f, 0f)), description(1), heard(at, gainDb = 0f, muted = true)).single()
        assertEquals(0f, plume.strength)
    }

    @Test
    fun fieldsUseTheirBearingWhenSetAndSurroundTheListenerOtherwise() {
        val built = description(1, kind = EmitterKind.FIELD)
        val offset = scene(Position(1f, 0f, 0f))
        val west = listener.copy(x = listener.x - 8f)
        val fan = plumesFor(offset, built, heard(west, gainDb = 0f)).single()
        assertEquals(PlumeExtent.Fan, fan.extent)
        close(PI.toFloat(), kotlin.math.abs(fan.direction))
        assertEquals(PlumeExtent.Surround, plumesFor(offset, built, heard(listener, 0f)).single().extent)
    }

    @Test
    fun localizedPlumesKeepTheBuiltBeamWidth() {
        val sounds = scene(Position(2f, 0f, 0f))
        assertNull(plumesFor(sounds, description(1), null).single().beamHalfAngle)
        val beam = plumesFor(sounds, description(1, beam = .32f), null).single()
        assertEquals(PlumeExtent.Point, beam.extent)
        assertEquals(.32f, beam.beamHalfAngle)
    }

    @Test
    fun aSourceMissingFromLiveTelemetryStopsReleasingInk() {
        val live = heard(listener, gainDb = 0f)
        val twoSounds = scene(Position(2f, 0f, 0f), Position(-2f, 0f, 0f))
        val plumes = plumesFor(twoSounds, description(2), live)
        assertTrue(plumes.first().strength > 0f)
        assertEquals(0f, plumes.last().strength)
    }

    @Test
    fun sceneColorsAreParsedAndJunkIsGrey() {
        assertEquals(0xFF26C6DA.toInt(), parseColor("#26c6da").toArgbInt())
        assertEquals(parseColor("not a color"), parseColor("#zz"))
    }

    private fun androidx.compose.ui.graphics.Color.toArgbInt(): Int =
        ((alpha * 255).toInt() shl 24) or ((red * 255).toInt() shl 16) or ((green * 255).toInt() shl 8) or (blue * 255).toInt()

    private fun layered(vararg layers: SoundLayer, kind: EmitterKind = EmitterKind.OBJECT, spl: Float = 50f) =
        description(1, spl = spl, kind = kind).let { built -> built.copy(sources = built.sources.map { it.copy(layers = layers.toList(), layersSeparable = true) }) }

    private fun layer(key: String, color: String, offset: Position? = null, mute: Boolean = false, solo: Boolean = false) =
        SoundLayer(key, key, 0f, solo, mute, offset, color, false)

    /** The sound's own formula, as [plumesFor] had it for one plume: 20 dB SPL faint, 65 dense. */
    private fun soundStrength(level: Float) = ((level - 20f) / 45f).coerceIn(.06f, 1f)

    /** A sound whose one layer holds all of it draws exactly as it did as one plume, in the layer's colour. */
    @Test
    fun aLayerHoldingAllOfItsSoundDrawsAsTheSoundDid() {
        val at = Position(listener.x + 10f, listener.y, 0f)
        val signal = SourceSignal(.5f, .3f, .2f, listOf(.5f))
        val whole = plumesFor(scene(Position(10f, 0f, 0f)), description(1, spl = 50f), heard(at, -4f, signal = signal)).single()
        val ink = inksFor(scene(Position(10f, 0f, 0f)), layered(layer("chords", "#ffc107")), heard(at, -4f, signal = signal)).single()
        val alone = ink.plumes.single()
        assertEquals(whole.strength, alone.strength)
        assertEquals(whole.signal, alone.signal)
        assertEquals(whole.direction, alone.direction)
        assertEquals(1f, alone.share)
        assertEquals(parseColor("#ffc107"), alone.color)
        assertEquals(whole, ink.plume.copy(color = whole.color), "the sound's own plume is as it was")
    }

    /**
     * Two layers of equal level each hold half the sound's power: each is drawn half of 3 dB,
     * 1.5 dB, fainter than the whole, with half its ink (both sound where their sound is), and
     * flashes as its own level does.
     */
    @Test
    fun layersShareTheirSoundsLevel() {
        val at = Position(listener.x + 10f, listener.y, 0f)
        val half = .5f / kotlin.math.sqrt(2f)
        val ink = inksFor(scene(Position(10f, 0f, 0f)), layered(layer("chords", "#ffc107"), layer("pings", "#ce93d8")), heard(at, 0f, signal = SourceSignal(.5f, .3f, .2f, listOf(half, half)))).single()
        assertEquals(2, ink.plumes.size)
        for (plume in ink.plumes) {
            close(soundStrength(50f - 1.50515f), plume.strength)
            close(.5f, plume.share)
            // 20·log10(0.5) − 1.50515 = −7.5257 dB of RMS: (50 − 7.5257 − 20) / 45.
            close((50f - 7.5257f - 20f) / 45f, plume.signal!!.strength)
        }
        assertEquals(listOf(parseColor("#ffc107"), parseColor("#ce93d8")), ink.plumes.map { it.color })
        // A ping struck: nearly all the power is its.
        val struck = inksFor(scene(Position(10f, 0f, 0f)), layered(layer("chords", "#ffc107"), layer("pings", "#ce93d8")), heard(at, 0f, signal = SourceSignal(.5f, .3f, .2f, listOf(.05f, .49f)))).single()
        assertTrue(struck.plumes[1].strength > struck.plumes[0].strength && struck.plumes[1].share > .9f)
    }

    /** A muted layer, one left out by another's solo, and a silent one draw nothing; the others draw on. */
    @Test
    fun aMutedOrSilentLayerDrawsNothing() {
        val at = Position(listener.x + 10f, listener.y, 0f)
        val signal = SourceSignal(.5f, .3f, .2f, listOf(.4f, 0f, .3f))
        val ink = inksFor(
            scene(Position(10f, 0f, 0f)),
            layered(layer("chords", "#ffc107", mute = true), layer("pings", "#ce93d8"), layer("swoosh", "#4fc3f7")),
            heard(at, 0f, signal = signal),
        ).single()
        assertEquals(listOf(0f, 0f), ink.plumes.take(2).map { it.strength }, "muted, then silent")
        assertTrue(ink.plumes[2].strength > 0f)
        val soloed = inksFor(
            scene(Position(10f, 0f, 0f)),
            layered(layer("chords", "#ffc107"), layer("pings", "#ce93d8", solo = true)),
            heard(at, 0f, signal = SourceSignal(.5f, .3f, .2f, listOf(.4f, .3f))),
        ).single()
        assertEquals(0f, soloed.plumes[0].strength, "left out by the other's solo")
        assertTrue(soloed.plumes[1].strength > 0f)
        val mutedSound = inksFor(scene(Position(10f, 0f, 0f)), layered(layer("chords", "#ffc107")), heard(at, 0f, muted = true, signal = SourceSignal(.5f, .3f, .2f, listOf(.5f)))).single()
        assertEquals(0f, mutedSound.plumes.single().strength, "a muted sound's layers draw nothing")
    }

    /** A placed layer is drawn at its sound's live place plus its offset, as a point even when its sound is ambient; one without a place at its sound's. */
    @Test
    fun aPlacedLayerIsDrawnAtItsOwnPlace() {
        val at = Position(listener.x + 10f, listener.y, 2f)
        val ink = inksFor(
            scene(Position(10f, 0f, 0f)),
            layered(layer("colour", "#ffc107"), layer("pings", "#ce93d8", Position(-10f, 8f, 1f)), kind = EmitterKind.FIELD),
            heard(at, 0f, signal = SourceSignal(.5f, .3f, .2f, listOf(.35f, .35f))),
        ).single()
        val (colour, pings) = ink.layers
        assertEquals(false, colour.placed)
        assertEquals(ink.offset, colour.offset)
        assertEquals(PlumeExtent.Fan, colour.plume.extent, "an unplaced layer of an ambient sound is drawn as its sound")
        assertEquals(true, pings.placed)
        assertEquals(Point(0f, 8f, 2f - listener.z + 1f), pings.offset)
        assertEquals(PlumeExtent.Point, pings.plume.extent)
        close((-PI / 2).toFloat(), pings.plume.direction)
    }

    /** Before the engine has measured a sound, its layers heard share it evenly; before the scene plays nothing is split. */
    @Test
    fun layersBeforeAMeasurementShareTheSoundEvenly() {
        val file = scene(Position(10f, 0f, 0f))
        val resting = inksFor(file, layered(layer("chords", "#ffc107"), layer("pings", "#ce93d8"), layer("swoosh", "#4fc3f7", mute = true)), null).single()
        assertEquals(listOf(RestingStrength, RestingStrength, 0f), resting.plumes.map { it.strength })
        close(.5f, resting.plumes[0].share)
        val at = Position(listener.x + 10f, listener.y, 0f)
        val live = inksFor(file, layered(layer("chords", "#ffc107"), layer("pings", "#ce93d8")), heard(at, 0f)).single()
        close(soundStrength(50f - 1.50515f), live.plumes[0].strength)
        assertEquals(1, plumesFor(file, null, null).size)
        assertTrue(inksFor(file, null, null).single().layers.isEmpty())
    }

    /**
     * The layers heard where their sound is take turns at its inlets, so a wind drawn layer by
     * layer puts no more springs in the water than the wind did; a placed layer has its own.
     */
    @Test
    fun aSoundsLayersTakeTurnsAtItsInlets() {
        val west = Position(listener.x - 8f, listener.y, 0f)
        val ink = inksFor(
            scene(Position(10f, 0f, 0f)),
            layered(layer("low", "#ffc107"), layer("body", "#ce93d8"), layer("air", "#4fc3f7", mute = true), layer("gust", "#66bb6a"), layer("far", "#ef5350", Position(0f, 9f, 0f)), kind = EmitterKind.FIELD),
            heard(west, 0f),
        ).single()
        assertEquals(listOf(0 to 3, 1 to 3, 0 to 3, 2 to 3, 0 to 1), ink.plumes.map { it.turn to it.turns })
        val sharing = ink.plumes.filterIndexed { index, _ -> index in listOf(0, 1, 3) }
        for (parts in listOf(1, 5, 8)) {
            for (part in 0 until parts) {
                val releasing = sharing.count { it.releasesFrom(part, parts) }
                assertEquals(if (parts >= 3) 1 else 3, releasing, "inlet $part of $parts")
            }
        }
    }

    /**
     * A layer is drawn half its distance in dB from its sound: at the sound's level + 5·log10 p
     * through the sound's formula. At 50 dB SPL: p = 1 is (50 − 20) / 45 = 0.6667, p = 0.25 is
     * 50 − 3.0103 → 0.5998, p = 0.01 is 50 − 10 → 0.4444, p = 0 nothing. Its measured density at
     * a sound RMS of 0.5 (−6.0206 dB): (50 − 6.0206 − 20) / 45 = 0.5329, then 3.0103 and 10 dB
     * less, 0.4660 and 0.3107.
     */
    @Test
    fun aLayerIsDrawnHalfItsDistanceInDecibelsFromItsSound() {
        val at = Position(listener.x + 10f, listener.y, 0f)
        val file = scene(Position(10f, 0f, 0f))
        val whole = inksFor(file, layered(layer("chords", "#ffc107")), heard(at, 0f, signal = SourceSignal(.5f, .3f, .2f, listOf(.5f)))).single().plumes.single()
        close(.6667f, whole.strength)
        close(.5329f, whole.signal!!.strength)
        // Layer RMS = 0.5·√p for p = 0.74, 0.25, 0.01, 0.
        val ink = inksFor(
            file,
            layered(layer("rest", "#ffc107"), layer("quarter", "#ce93d8"), layer("hundredth", "#4fc3f7"), layer("silent", "#66bb6a")),
            heard(at, 0f, signal = SourceSignal(.5f, .3f, .2f, listOf(.5f * kotlin.math.sqrt(.74f), .25f, .05f, 0f))),
        ).single()
        val (_, quarter, hundredth, silent) = ink.plumes
        close(.5998f, quarter.strength)
        close(.4660f, quarter.signal!!.strength)
        close(.4444f, hundredth.strength)
        close(.3107f, hundredth.signal!!.strength)
        assertEquals(0f, silent.strength)
        assertEquals(0f, silent.signal!!.strength)
        assertEquals(0f, silent.share)
    }

    /**
     * A layer that is not heard is not seen: all of it down to 24 dB under its sound, half of it
     * 30 dB under, none 36 dB under or below. A placed layer 30 dB under (RMS 10^(−30/20) =
     * 0.03162 of the sound's) releases half its ink; one 40 dB under (0.01) draws nothing.
     */
    @Test
    fun aLayerFarUnderItsSoundFadesFromSight() {
        close(1f, seenShare(1f))
        close(1f, seenShare(.00398f)) // −24.0 dB
        close(.5f, seenShare(.001f)) // −30 dB
        assertEquals(0f, seenShare(.00025f)) // −36.0 dB
        assertEquals(0f, seenShare(0f))
        val at = Position(listener.x + 10f, listener.y, 0f)
        val ink = inksFor(
            scene(Position(10f, 0f, 0f)),
            layered(layer("chords", "#ffc107"), layer("pings", "#4fc3f7", Position(-2f, 0f, 0f)), layer("swoosh", "#66bb6a", Position(2f, 0f, 0f))),
            heard(at, 0f, signal = SourceSignal(1f, .3f, .2f, listOf(1f, .03162f, .01f))),
        ).single()
        val (_, pings, swoosh) = ink.plumes
        close(.5f, pings.share)
        assertTrue(pings.strength > 0f)
        assertEquals(0f, swoosh.share)
        assertEquals(0f, swoosh.strength)
        assertEquals(0f, swoosh.signal!!.strength)
    }

    /**
     * The layers heard where their sound is share its ink by amplitude: powers 0.64, 0.25 and 0.02
     * are amplitudes 0.8, 0.5 and 0.14142, of 1.44142 together, so shares 0.5550, 0.3469 and
     * 0.0981, which add up to 1. A layer with a place of its own (power 0.09) releases its own ink
     * in full.
     */
    @Test
    fun unplacedLayersShareTheInkByAmplitudeAndAPlacedOneHasItsOwn() {
        val at = Position(listener.x + 10f, listener.y, 0f)
        val ink = inksFor(
            scene(Position(10f, 0f, 0f)),
            layered(layer("chords", "#ffc107"), layer("colour", "#ce93d8"), layer("pings", "#4fc3f7", Position(-2f, 0f, 0f)), layer("swoosh", "#66bb6a")),
            heard(at, 0f, signal = SourceSignal(1f, .3f, .2f, listOf(.8f, .5f, .3f, kotlin.math.sqrt(.02f)))),
        ).single()
        val shares = ink.plumes.map { it.share }
        close(.5550f, shares[0])
        close(.3469f, shares[1])
        close(1f, shares[2])
        close(.0981f, shares[3])
        close(1f, shares[0] + shares[1] + shares[3])
    }

    /**
     * Calm 2, spread, as the scene builder describes it: the listener at (10, 10, 1.2), the sound
     * 2 m north at (10, 12, 1.2). Each placed layer is drawn from the sound's place plus its offset
     * less the listener, x east (right on screen) and y north (up): the colour (0, 0, 1.5) at
     * (0, 2, 1.5), straight up the screen, −π/2; the pings (−2, −0.5, 0) at (−2, 1.5, 0),
     * atan2(−1.5, −2) = −2.4981, up and to the left; the swoosh (1.2, −2.6, 0.6) at (1.2, −0.6,
     * 0.6), atan2(0.6, 1.2) = 0.4636, down and to the right.
     */
    @Test
    fun calm2SpreadsLayersAreDrawnWhereTheyArePlaced() {
        val spreadListener = Position(10f, 10f, 1.2f)
        val sound = Position(10f, 12f, 1.2f)
        val described = layered(
            layer("chords", "#ff6b35"),
            layer("colour", "#64ff35", Position(0f, 0f, 1.5f)),
            layer("pings", "#35c9ff", Position(-2f, -.5f, 0f)),
            layer("swoosh", "#d035ff", Position(1.2f, -2.6f, .6f)),
            kind = EmitterKind.FIELD,
        ).let { built -> built.copy(listener = spreadListener, sources = built.sources.map { it.copy(position = sound) }) }
        val ink = inksFor(scene(Position(0f, 2f, 0f)), described, heard(sound, 0f, signal = SourceSignal(1f, .8f, .01f, listOf(.9f, .3f, .3f, .1f)))).single()
        val (chords, colour, pings, swoosh) = ink.layers
        closeTo(Point(0f, 2f, 0f), chords.offset)
        assertEquals(PlumeExtent.Fan, chords.plume.extent)
        closeTo(Point(0f, 2f, 1.5f), colour.offset)
        close((-PI / 2).toFloat(), colour.plume.direction)
        closeTo(Point(-2f, 1.5f, 0f), pings.offset)
        close(-2.4981f, pings.plume.direction)
        closeTo(Point(1.2f, -.6f, .6f), swoosh.offset)
        close(.4636f, swoosh.plume.direction)
        assertTrue(listOf(colour, pings, swoosh).all { it.placed && it.plume.extent == PlumeExtent.Point && it.plume.share == 1f })
    }
}
