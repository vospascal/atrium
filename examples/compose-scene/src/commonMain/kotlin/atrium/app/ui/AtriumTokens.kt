package atrium.app.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/*
 * Every colour, type size and repeated spacing of the app is named here by the job it does, so
 * a panel asks for "the selected row" or "the body text" and never for a grey. This is the only
 * file with colour literals: `TokenSourceTest` fails when one appears anywhere else. A sound's
 * own colour is not here, because it is data from the scene (`#rrggbb`, `parseColor`, the
 * swatches in `Identity.kt`).
 *
 * `AtriumTokensContrastTest` computes the WCAG contrast of every pair these colours are drawn
 * in, in both themes. Add a colour here, add its pair there, and the build tells you if it is
 * too faint.
 */

/**
 * The app's colours, named by role, for one theme. [Light] is paper, [Dark] is near-black; read
 * the current one with [current]. Colours with an alpha are drawn over [surface] or over the
 * row they sit on, and the contrast test blends them the same way.
 */
@Immutable
internal data class AtriumTokens(
    /** Whether this is the dark theme, for the few things drawn differently on dark: the loudness ramp runs the other way. */
    val dark: Boolean,
    /** The window and every panel: what everything else is drawn on. */
    val surface: Color,
    /** Text, and every mark drawn in the same ink: icons, slider fills, neutral map marks. */
    val text: Color,
    /** Secondary text: notes, units, the numbers of a track. */
    val textMuted: Color,
    /** Text of something that cannot be used now (Redo with nothing to redo). Exempt from the text minimum; the test holds it apart from the surface. */
    val textDisabled: Color,
    /** The line that says a scene did not start. */
    val textError: Color,
    /** The fill of the chosen half of a choice, of a primary button and of a play button. */
    val controlFill: Color,
    /** What is written or drawn on [controlFill]. */
    val onControlFill: Color,
    /** The outline of a control or a text field that is not chosen: the edge that says it can be pressed. */
    val controlOutline: Color,
    /** The ring around a slider that has the keyboard. */
    val focusRing: Color,
    /** A hairline between regions and under a row of the player's lists. */
    val divider: Color,
    /** The unfilled part of a slider, a range or a meter, the lanes of a chart, the rings of a map and an empty voice's dot. */
    val rail: Color,
    /** Every other row of a list, so a long list keeps its lines. */
    val rowZebra: Color,
    /** A row under the pointer. */
    val rowHover: Color,
    /** The scene playing now in the player's list. */
    val rowActive: Color,
    /** The row selected in a list; it also gets [rowSelectedMark]. */
    val rowSelected: Color,
    /** The bar on the left edge of the selected row. */
    val rowSelectedMark: Color,
    /** The border between two panels while the pointer is over it. */
    val splitterHover: Color,
    /** A scroll bar at rest. */
    val scrollbarThumb: Color,
    /** A scroll bar under the pointer. */
    val scrollbarThumbHover: Color,
    /** The veil behind a dialog; it takes every press, so nothing under it changes. */
    val scrim: Color,
    /** A note laid over the map, such as the loudness legend: the surface, a little see-through. */
    val overlaySurface: Color,
    /** The outline of a panel that is hidden, in the top bar's panel toggles. */
    val panelToggleOff: Color,
    /** The line at "now" in the timeline, the tracks and the analysis. */
    val playhead: Color,
    /** The unchosen part of the player's view switch (Zen 2, Zen 3, 3D Map): filled in light, open in dark. */
    val segment: Color,
    /** The label of [segment]. */
    val onSegment: Color,
    /** The chosen part of the view switch. */
    val segmentChosen: Color,
    /** The label of [segmentChosen]. */
    val onSegmentChosen: Color,
    /** The outline round the whole view switch. */
    val segmentOutline: Color,
    /** The one colour every plume is drawn in when the ink is monochrome: the opposite of the surface. */
    val monochromeInk: Color,
    /** The rings round the listener on the player's map and in the ink. */
    val listenerRing: Color,
    /** The mixer meter's lit zone for a sound that reaches the listener below [AtriumMeter.CalmUpTo]: calm. */
    val meterCalm: Color,
    /** The meter's zone from [AtriumMeter.CalmUpTo] to [AtriumMeter.LoudUpTo]: loud. */
    val meterLoud: Color,
    /** The meter's zone above [AtriumMeter.LoudUpTo]: too loud to listen to for long. */
    val meterTooLoud: Color,
) {
    companion object {
        val Light = AtriumTokens(
            dark = false,
            surface = Color(0xFFFCFBF9),
            text = Color(0xFF151515),
            textMuted = Color(0xFF68696C),
            textDisabled = Color(0xFFE4E2DF),
            textError = Color(0xFFBF513A),
            controlFill = Color(0xFF151515),
            onControlFill = Color(0xFFFCFBF9),
            controlOutline = Color(0xFF908E8C),
            focusRing = Color(0x78151515),
            divider = Color(0xFFE4E2DF),
            rail = Color(0xFFE4E2DF),
            rowZebra = Color(0x73F0EFED),
            rowHover = Color(0xFFF0EFED),
            rowActive = Color(0xFFF0EFED),
            rowSelected = Color(0x12151515),
            rowSelectedMark = Color(0xFF151515),
            splitterHover = Color(0x78151515),
            scrollbarThumb = Color(0x38151515),
            scrollbarThumbHover = Color(0x78151515),
            scrim = Color(0x2E151515),
            overlaySurface = Color(0xEBFCFBF9),
            panelToggleOff = Color(0x4D151515),
            playhead = Color(0x80151515),
            segment = Color(0xFF151515),
            onSegment = Color(0xFFFCFBF9),
            segmentChosen = Color(0xFFFCFBF9),
            onSegmentChosen = Color(0xFF151515),
            segmentOutline = Color(0xFF151515),
            monochromeInk = Color(0xFF000000),
            listenerRing = Color(0x4D6B7075),
            meterCalm = Color(0xFF2E7D4A),
            meterLoud = Color(0xFF9A6500),
            meterTooLoud = Color(0xFFC03A2B),
        )

        val Dark = AtriumTokens(
            dark = true,
            surface = Color(0xFF0E0F10),
            text = Color(0xFFEDEBE7),
            textMuted = Color(0xFF9A9C9F),
            textDisabled = Color(0xFF2A2C2E),
            textError = Color(0xFFD0583F),
            controlFill = Color(0xFFEDEBE7),
            onControlFill = Color(0xFF0E0F10),
            controlOutline = Color(0xFF5C6165),
            focusRing = Color(0x5EEDEBE7),
            divider = Color(0xFF2A2C2E),
            rail = Color(0xFF2A2C2E),
            rowZebra = Color(0x731B1D1F),
            rowHover = Color(0xFF1B1D1F),
            rowActive = Color(0xFF1B1D1F),
            rowSelected = Color(0x12EDEBE7),
            rowSelectedMark = Color(0xFFEDEBE7),
            splitterHover = Color(0x73EDEBE7),
            scrollbarThumb = Color(0x38EDEBE7),
            scrollbarThumbHover = Color(0x73EDEBE7),
            scrim = Color(0x2EEDEBE7),
            overlaySurface = Color(0xEB0E0F10),
            panelToggleOff = Color(0x4DEDEBE7),
            playhead = Color(0x80EDEBE7),
            segment = Color(0x00000000),
            onSegment = Color(0xFFEDEBE7),
            segmentChosen = Color(0xFFF4F3F1),
            onSegmentChosen = Color(0xFF0E0F10),
            segmentOutline = Color(0xFFEDEBE7),
            monochromeInk = Color(0xFFFFFFFF),
            listenerRing = Color(0x80E8E8E8),
            meterCalm = Color(0xFF5DBB7B),
            meterLoud = Color(0xFFE0A030),
            meterTooLoud = Color(0xFFF0705F),
        )

        /** The tokens of the theme being drawn. */
        val current: AtriumTokens
            @Composable @ReadOnlyComposable get() = LocalAtriumTokens.current
    }
}

internal val LocalAtriumTokens = staticCompositionLocalOf { AtriumTokens.Light }

/** Light, dark, or whichever the system uses. */
internal enum class Appearance { Auto, Light, Dark }

/** The tokens for [appearance], read by everything inside [content]. Auto follows the system. */
@Composable
internal fun AtriumTheme(appearance: Appearance, content: @Composable () -> Unit) {
    val dark = when (appearance) {
        Appearance.Auto -> isSystemInDarkTheme()
        Appearance.Light -> false
        Appearance.Dark -> true
    }
    CompositionLocalProvider(LocalAtriumTokens provides if (dark) AtriumTokens.Dark else AtriumTokens.Light, content = content)
}

/**
 * What to write on a sound's own colour: black or white, whichever reads better. A colour
 * lighter than the middle grey of contrast (relative luminance 0.179) gets black, a darker one
 * white, which is 4.58 to 1 or better on every colour there is. The sound's colour is the
 * scene's and stays data; this is the token rule that keeps text on it readable.
 */
internal fun onSoundColor(sound: Color): Color = if (sound.luminance() > MiddleGreyLuminance) Color(0xFF000000) else Color(0xFFFFFFFF)

/** The relative luminance at which black and white contrast equally with a colour: (1.05 / (L + 0.05)) = ((L + 0.05) / 0.05). */
private const val MiddleGreyLuminance = 0.179f

/**
 * The colour of a sound whose scene gives none, or one that is not `#rrggbb`: a mid grey, so
 * it is drawn and not lost. Data, the same in both themes.
 */
internal val UnknownSoundColor = Color(0xFF8A9199)

/**
 * The bands of the loudness map from quietest to loudest: one blue, from near the paper to deep.
 * Data of a chart, the same in both themes; the dark map reads it the other way round
 * (`loudnessColor`).
 */
internal val LoudnessRamp = listOf(
    Color(0xFFCDE2FB), Color(0xFF9EC5F4), Color(0xFF6DA7EC), Color(0xFF3987E5), Color(0xFF256ABF), Color(0xFF184F95), Color(0xFF0D366B),
)

/**
 * The colours of the editor map's features drawn as a watercolour plan sheet (`atrium.app.features`):
 * data of a drawing, not roles of the interface, so it is not a field of [AtriumTokens] and no
 * contrast pair names it. It lives here only so that no colour is written elsewhere. One palette:
 * the map is pigment on a light sheet in either theme (`EditorMap`), as watercolour has no dark
 * version: on a dark ground its shades and shadows vanish.
 */
internal class PlanPalette(
    /** A tree's leaves from shade to highlight: four steps, tone 0 to 1. */
    val tree: List<Color>,
    /** A pine's needles, shade to light: darker and bluer than a broadleaf's. */
    val pine: List<Color>,
    /** A birch's leaves, shade to light: paler and yellower than a broadleaf's. */
    val birch: List<Color>,
    /** A bush's and a hedge's leaves: a little more olive. */
    val bush: List<Color>,
    /** A wood's crowns: the tree's greens, deeper. */
    val wood: List<Color>,
    /** The soft wash under a wood's crowns. */
    val woodWash: Color,
    /** The dark strokes of a sparse crown's branches. */
    val branch: Color,
    /** A cast shadow, before its own faint alpha. */
    val shadow: Color,
    /** Water, teal as a planted pond's, from its shallow edge to the deep. */
    val water: List<Color>,
    /** The pale line of a ripple or of a brook's middle. */
    val ripple: Color,
    /** Reeds: green to ochre strokes. */
    val reeds: List<Color>,
    /** A field's stipple: ochre, olive and tan marks. */
    val field: List<Color>,
    /** The shade side, ink line and cracks of a stone. */
    val rockShade: Color,
    /** A fence's line and posts. */
    val fence: Color,
    /** Weathered timber, lit and shaded: split rails and a gate. */
    val timber: List<Color>,
    /** A dirt track: its sandy earth, the darker edge of it, and the specks of footprints in it. */
    val path: List<Color>,
    /** The bed of shallow water: sand from its pale edge to its darker deep. */
    val bed: List<Color>,
    /** Boulders and pebbles: four pale stone tones, picked by seed. */
    val pebbles: List<Color>,
    /** The light on a boulder's top left. */
    val stoneLit: Color,
    /** A boulder's face turned from the light, cut off by a ridge. */
    val stoneDark: Color,
    /** The warm stains on a boulder's lit face: ochre and rust. */
    val stain: List<Color>,
    /** A meadow field: ground, mottle dark and light, strands dark, mid and ochre, seed heads, and a pink flower. */
    val meadow: List<Color>,
    /** A crop field: ground, mottle dark and light, stalks dark, mid and light, poppy red, and the tramlines. */
    val crop: List<Color>,
    /** A cut hay field: ground, mottle dark and light, stubble dark, mid and light, the straw, its shade and its light, a bale's rings. */
    val hay: List<Color>,
    /** A grazed pasture, and the grass round a crop: ground, mottle dark and light, blades dark, mid and light. */
    val pasture: List<Color>,
    /** Damp grassland: ground, mottle dark and light, blades dark, mid and light, rushes dark and light, their seed heads, a puddle. */
    val dampGround: List<Color>,
    /** Rough grassland: the grass, its darker and paler mottle, bare sand, a tussock, fine blades dark and light. */
    val rough: List<Color>,
    /** Heather: its mauve haze, the flowers pink and purple, and the woody brown between. */
    val heather: List<Color>,
    /** Meadow flowers in a field: cream, buttercup, pale violet. */
    val flower: List<Color>,
    /** The lusher grass a feature leaves round it: under crowns, and round water. */
    val undergrowth: Color,
    val damp: Color,
    /** The ground under the features: a sage wash, and the deeper sage of its blotches. */
    val ground: Color,
    val groundBlotch: Color,
    /** The warm mottling of the paper, and the specks of its grain. */
    val paperWarm: Color,
    val paperSpeck: Color,
) {
    companion object {
        val Light = PlanPalette(
            tree = listOf(Color(0xFF264822), Color(0xFF46762E), Color(0xFF80AA3E), Color(0xFFC4D660)),
            pine = listOf(Color(0xFF1B3528), Color(0xFF2C5236), Color(0xFF4C7447), Color(0xFF86A465)),
            birch = listOf(Color(0xFF3E5E26), Color(0xFF6A9038), Color(0xFF9EBE52), Color(0xFFD2E080)),
            bush = listOf(Color(0xFF2E4A24), Color(0xFF58802E), Color(0xFF9AB046), Color(0xFFD2D870)),
            wood = listOf(Color(0xFF1E3C20), Color(0xFF38662B), Color(0xFF688F38), Color(0xFFA6BE52)),
            woodWash = Color(0xFF6E9A48),
            branch = Color(0xFF3A2E22),
            shadow = Color(0xFF3A3326),
            water = listOf(Color(0xFF8FBDB2), Color(0xFF6A9F95), Color(0xFF4F857C), Color(0xFF3B6B64)),
            ripple = Color(0xFFE4F2EC),
            reeds = listOf(Color(0xFF6E8E3C), Color(0xFF8E9A44), Color(0xFFB4A048), Color(0xFFC2B060)),
            field = listOf(Color(0xFFB4A046), Color(0xFF909C44), Color(0xFFC8B068), Color(0xFFA09044)),
            rockShade = Color(0xFF5C564E),
            fence = Color(0xFF4A3F34),
            timber = listOf(Color(0xFF9A7A56), Color(0xFF6E5236)),
            path = listOf(Color(0xFFCDBF95), Color(0xFFB2A27A), Color(0xFF9A896A)),
            bed = listOf(Color(0xFFE4D6B0), Color(0xFFCDBB8E)),
            pebbles = listOf(Color(0xFFE4DED2), Color(0xFFD6CEBF), Color(0xFFCBC3B3), Color(0xFFDDD6C8)),
            stoneLit = Color(0xFFFFFFFF),
            stoneDark = Color(0xFF4E4E58),
            stain = listOf(Color(0xFFE09A5A), Color(0xFFB8703E), Color(0xFFCDB07A)),
            meadow = listOf(Color(0xFF9AAA5C), Color(0xFF7F9548), Color(0xFFB3BC72), Color(0xFF6C873A), Color(0xFF9AAA4E), Color(0xFFC3B46C), Color(0xFFCDBE8A), Color(0xFFD0708E)),
            crop = listOf(Color(0xFFD0B05A), Color(0xFFB6943F), Color(0xFFE0C677), Color(0xFFA98637), Color(0xFFC9A24C), Color(0xFFE8D08A), Color(0xFFD8402F), Color(0xFFB09048)),
            hay = listOf(Color(0xFFA9BC6F), Color(0xFF93A85D), Color(0xFFBDCB85), Color(0xFF7E9447), Color(0xFFA2B160), Color(0xFFC6CF92), Color(0xFFD8C489), Color(0xFFB49C5E), Color(0xFFECDDA4), Color(0xFF9E844A)),
            pasture = listOf(Color(0xFFA3B767), Color(0xFF8EA456), Color(0xFFB7C57D), Color(0xFF7B9246), Color(0xFF9CAF5E), Color(0xFFC0CA89)),
            dampGround = listOf(Color(0xFF9AB26A), Color(0xFF839D58), Color(0xFFAFC27E), Color(0xFF6E8A47), Color(0xFF93A95C), Color(0xFFBAC88C), Color(0xFF56723A), Color(0xFF76924A), Color(0xFF8A6A48), Color(0xFF9DB7B3)),
            rough = listOf(Color(0xFFB2B56B), Color(0xFF9A9E55), Color(0xFFC6C580), Color(0xFFD2C392), Color(0xFF6F7A3E), Color(0xFF8C9150), Color(0xFFCACB8E)),
            heather = listOf(Color(0xFFC9A6BC), Color(0xFFD4A9C6), Color(0xFFA27A98), Color(0xFF7E6A5A)),
            flower = listOf(Color(0xFFFBF4E2), Color(0xFFEFCB4E), Color(0xFFC4AEDA)),
            undergrowth = Color(0xFF8DAE78),
            damp = Color(0xFF9DBE86),
            ground = Color(0xFFDCE5D3),
            groundBlotch = Color(0xFFB4C8A8),
            paperWarm = Color(0xFFEBDDB8),
            paperSpeck = Color(0xFF6E5E46),
        )
    }
}

/**
 * The type scale, named by what the text is. Every `PaperText` and every measured label takes one
 * of these; `TokenSourceTest` fails on a size written as a number.
 */
internal object AtriumType {
    /** Hour and ruler marks on a chart. */
    val Tick = 9.sp
    /** The legend under the loudness map, the L90 mark. */
    val Legend = 10.sp
    /** Names of tracks, meters and lanes. */
    val Annotation = 11.sp
    /** Chip labels, row captions, notes in a panel. */
    val Label = 12.sp
    /** Section headings, a sound's name on the map, settings notes. */
    val Caption = 13.sp
    /** Body text and buttons. */
    val Body = 14.sp
    /** A line of values that is read, such as "Level 65 dB at 1 m". */
    val BodyLarge = 15.sp
    /** Back to the player, a message in a short column. */
    val Action = 16.sp
    /** The sound line under a scene's name, the mini player's title. */
    val Subtitle = 17.sp
    /** Tabs of the player and its Prev and Next, a dialog's field. */
    val Heading = 18.sp
    /** The wordmark and the label of the play button. */
    val Wordmark = 20.sp
    /** A scene's name in the top bar, the player's list and a dialog. */
    val Headline = 22.sp
    /** A sound's name at the top of the inspector. */
    val Name = 26.sp
    /** The title of the dialog that opens a scene. */
    val DialogTitle = 28.sp
    /** The scene's name over the ink. */
    val Display = 40.sp
    /** The page title of the player's lists. */
    val Hero = 52.sp
}

/** The corners of controls and panels. */
internal object AtriumShape {
    /** A button, a text field, the loudness legend, the focus ring. */
    val Control = 6.dp
    /** A scene's cover and a small outlined label. */
    val Thumbnail = 4.dp
    /** A dialog. */
    val Sheet = 10.dp
    /** The corner of a drawn icon or a small bar. */
    val Mark = 2.dp
    /** A clip in the tracks. */
    val Clip = 3.dp
    /** A chip: round at both ends, as a percentage of its height. */
    const val Pill = 50
}

/** Spacings that repeat; one-off gaps stay where they are used. */
internal object AtriumSpace {
    /** The inset of the inspector, the library and the lists of the player, from the edge of the panel. */
    val PanelGutter = 22.dp
    /** The inset of the bottom panels and of a list's rows, from the edge of the panel. */
    val PanelEdge = 14.dp
    /** The space above a heading in the inspector, and between its sections. */
    val SectionGap = 22.dp
    /** The inset of the player's screens and of a dialog. */
    val ScreenGutter = 24.dp
    /** The space above the wordmark of a player screen. */
    val ScreenTop = 22.dp
}

/** What the mixer's meter calls calm, loud and too loud: where its zones change, in dB SPL at the listener. */
internal object AtriumMeter {
    /** Up to here a sound is calm to listen to: about a busy room's level. */
    const val CalmUpTo = 70f
    /** Up to here it is loud; above it is too loud to listen to for long (the common 85 dB limit for a working day). */
    const val LoudUpTo = 85f
}

/** Sizes of what is pressed or dragged, and the heights of rows that are pressed. */
internal object AtriumSize {
    /** The smallest a pressed control should be, in dp (WCAG 2.5.8). `ControlSizeTest` lists what is smaller. */
    val MinimumTarget = 24.dp
    /** A button of the bar under the layers. */
    val ActionIcon = 34.dp
    /** A panel toggle in the top bar. */
    val PanelToggle = 30.dp
    /** The ear in front of a layer and a group: small enough for a dense list. */
    val Ear = 22.dp
    /** A slider's pressable band; the line itself is 2 dp. */
    val SliderBand = 28.dp
    /** The grip of the border between two panels; the line is 1 dp. */
    val SplitterGrip = 7.dp
    /** The width of a scroll bar's track. */
    val ScrollbarTrack = 10.dp
    /** A voice's row in the tracks. */
    val TrackRow = 17.dp
    /** A weather lane's row in the tracks. */
    val LaneRow = 14.dp
    /** A sound's layer's row in the tracks. */
    val LayerRow = 13.dp
    /** A mixer strip's width. */
    val MixerStrip = 112.dp
    /** The mini map's diameter on a mixer strip. */
    val MixerMap = 64.dp
    /** The meter's bar on a mixer strip, and the fader's travel beside it, as wide as they are drawn. */
    val MixerMeterBar = 12.dp
    val MixerFader = 36.dp
    /** The shortest a strip's fader and meter may be drawn; a shorter panel scrolls. */
    val MixerFaderTravel = 90.dp
}
