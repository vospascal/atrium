package atrium.app.player

import atrium.app.bearingLabel
import atrium.engine.HeadTrackingStatus
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import atrium.app.AgentControl
import atrium.app.session.Session
import atrium.app.ui.Look
import atrium.app.ui.PaperLevel
import kotlin.math.roundToInt
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import atrium.app.editor.ToolButton
import atrium.app.ui.AtriumSpace
import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType
import atrium.app.ui.PaperText
import atrium.app.ui.Wordmark
import atrium.app.ui.node

/**
 * The Settings tab's pages: [Listening] (where the sound goes and how it sounds, the scene's volume),
 * [RoomSetup] (the listening setups), [Appearance] and [Tools]. Only this tab changed: the player's own
 * screens (Home, Scenes and their tabs) are as they were.
 */
internal enum class SettingsPage(val label: String, val id: String) {
    Listening("Now playing", "listening"),
    RoomSetup("Room setup", "room-setup"),
    Appearance("Appearance", "appearance"),
    Tools("Tools", "tools"),
}

/** What each page is for, under its name in the narrow window's list. */
private fun SettingsPage.about(): String = when (this) {
    SettingsPage.Listening -> "Play on, the listening setup and the volume"
    SettingsPage.RoomSetup -> "Listening setups: headphones, or speakers in a room"
    SettingsPage.Appearance -> "Theme and the ink of the scenes"
    SettingsPage.Tools -> "The scene editor and agent control"
}

/** From this width the Settings tab has a sidebar of its pages; narrower it is a list that opens each one. */
private val WideFrom = 720.dp

/**
 * The Settings tab. A wide window shows a sidebar of its pages beside the one open; a narrow one (the
 * phone-shaped player) shows the two choices at the top and a list that opens the other pages. What must
 * be asked before a choice is made (an Apple TV's PIN, casting in stereo) opens over it.
 */
@Composable
internal fun Settings(session: Session, look: Look, control: AgentControl?, onEdit: () -> Unit) {
    var page by remember { mutableStateOf<SettingsPage?>(null) }
    // The setup being edited stays while another page is looked at, as a document does in another tab.
    var editing by remember { mutableStateOf<SetupDraft?>(null) }
    var prompt by remember { mutableStateOf<OutputPrompt?>(null) }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val wide = maxWidth >= WideFrom
        val shown = page ?: if (wide) SettingsPage.Listening else null
        val back = { page = null }
        val content: @Composable () -> Unit = {
            when (shown) {
                null -> SettingsList(session, onPrompt = { prompt = it }, onSelect = { page = it })
                SettingsPage.Listening -> ListeningPage(session, wide, onPrompt = { prompt = it }, onBack = back)
                SettingsPage.RoomSetup -> RoomSetup(session, wide, editing, onEditing = { editing = it }, onBack = back)
                SettingsPage.Appearance -> AppearancePage(look, wide, onBack = back)
                SettingsPage.Tools -> ToolsPage(control, wide, onEdit = onEdit, onBack = back)
            }
        }
        if (wide && shown != null) {
            Row(Modifier.fillMaxSize()) {
                SettingsSidebar(shown, onSelect = { page = it })
                Box(Modifier.weight(1f).fillMaxHeight()) { content() }
            }
        } else {
            content()
        }
        prompt?.let { asked -> OutputPromptSheet(asked, session, onPrompt = { prompt = it }, onDone = { prompt = null }) }
    }
}

/** The wide Settings tab's left column: the wordmark, then its pages. [shown] is the one open. */
@Composable
private fun SettingsSidebar(shown: SettingsPage, onSelect: (SettingsPage) -> Unit) {
    Row(Modifier.fillMaxHeight()) {
        Column(Modifier.width(SidebarWidth).fillMaxHeight().padding(vertical = AtriumSpace.ScreenTop)) {
            Box(Modifier.padding(horizontal = AtriumSpace.ScreenGutter)) { Wordmark() }
            Spacer(Modifier.height(24.dp))
            SettingsPage.entries.forEach { entry ->
                val selected = entry == shown
                Row(
                    Modifier.fillMaxWidth()
                        .background(if (selected) AtriumTokens.current.rowActive else AtriumTokens.current.surface)
                        .clickable(role = Role.Tab) { onSelect(entry) }
                        .semantics { this.selected = selected }
                        .node(id = "settings.${entry.id}", name = entry.label)
                        .padding(horizontal = AtriumSpace.ScreenGutter, vertical = 10.dp),
                ) {
                    PaperText(
                        entry.label, AtriumType.Heading,
                        if (selected) AtriumTokens.current.text else AtriumTokens.current.textMuted,
                        if (selected) FontWeight.Bold else FontWeight.Normal,
                    )
                }
            }
        }
        Box(Modifier.width(1.dp).fillMaxHeight().background(AtriumTokens.current.divider))
    }
}

private val SidebarWidth = 232.dp

/**
 * The narrow Settings tab: the two choices first, as they are what is changed most, then a list of the
 * other pages, each with a line on what it holds.
 */
@Composable
private fun SettingsList(session: Session, onPrompt: (OutputPrompt) -> Unit, onSelect: (SettingsPage) -> Unit) {
    Page("Settings", wide = false) {
        Spacer(Modifier.height(8.dp))
        ListeningChoices(session, onPrompt)
        Spacer(Modifier.height(20.dp))
        listOf(SettingsPage.RoomSetup, SettingsPage.Appearance, SettingsPage.Tools).forEach { entry ->
            Box(Modifier.fillMaxWidth().height(1.dp).background(AtriumTokens.current.divider))
            Row(
                Modifier.fillMaxWidth()
                    .clickable(role = Role.Button) { onSelect(entry) }
                    .node(id = "settings.${entry.id}", name = entry.label)
                    .padding(vertical = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    PaperText(entry.label, AtriumType.Headline, weight = FontWeight.Bold)
                    PaperText(entry.about(), AtriumType.BodyLarge, AtriumTokens.current.textMuted)
                }
                PaperText("›", AtriumType.Headline, AtriumTokens.current.textMuted)
            }
        }
    }
}

/** The wide Settings tab's first page: where the sound goes, how it sounds, and the scene's volume. */
@Composable
private fun ListeningPage(session: Session, wide: Boolean, onPrompt: (OutputPrompt) -> Unit, onBack: () -> Unit) {
    Page("Now playing", wide, onBack) {
        ListeningChoices(session, onPrompt)
    }
}

/**
 * What plays and how ("5.1 surround · Automatic"), the Play on and Listening setup cards, and while a scene
 * plays its volume and the output's loudest peak.
 */
@Composable
private fun ListeningChoices(session: Session, onPrompt: (OutputPrompt) -> Unit) {
    PaperText(
        playingLine(session.output.selected, session.output.castInStereo), AtriumType.BodyLarge, AtriumTokens.current.textMuted,
        modifier = Modifier.node(id = "output.line"),
    )
    Spacer(Modifier.height(12.dp))
    OutputCards(session, onPrompt)
    Section("Calibration")
    PaperText(
        "Kept with ${session.output.selected.name}.", AtriumType.Caption, AtriumTokens.current.textMuted,
        modifier = Modifier.node(id = "output.calibration.setup"),
    )
    Spacer(Modifier.height(8.dp))
    CalibrationControls(session.output.calibration, "output.calibration", session.output::calibrate)
    val headTracking = session.telemetry?.headTracking
    if (session.engine != null && headTracking != null && headTracking != HeadTrackingStatus.OFF) {
        Section("Head tracking")
        Row(verticalAlignment = Alignment.CenterVertically) {
            PaperText(
                when (headTracking) {
                    HeadTrackingStatus.RECEIVING -> "Facing ${session.telemetry?.listenerFacing?.let(::bearingLabel)}"
                    else -> "Waiting for head movement"
                },
                AtriumType.BodyLarge, AtriumTokens.current.textMuted, modifier = Modifier.node(id = "output.head"),
            )
            Spacer(Modifier.width(16.dp))
            ToolButton(
                "Centre head", enabled = headTracking == HeadTrackingStatus.RECEIVING, id = "output.centre-head",
                hint = CentreHeadHint, onClick = session::centreHead,
            )
        }
    }
    if (session.engine != null) {
        Section("Volume")
        val volume = rememberListeningVolume(session)
        PaperText("${(volume.level * 100).roundToInt()} %", AtriumType.BodyLarge, AtriumTokens.current.textMuted)
        PaperLevel(volume.level, onChange = volume::set, name = "Volume", modifier = Modifier.fillMaxWidth())
        Spacer(Modifier.height(12.dp))
        val peak = session.telemetry?.peaksDb?.maxOrNull()
        PaperText(
            "Peak ${peak?.let { "${it.roundToInt()} dBFS" } ?: "—"}", AtriumType.Caption, AtriumTokens.current.textMuted,
            modifier = Modifier.node(id = "output.peak"),
        )
    }
}

/**
 * A page of settings: its [title] large (none for the editor of a setup, which names itself), and its [content] under it, scrolling, as wide as reads well. On a phone
 * it starts with the wordmark and, where it was opened from the Settings list, a way [back] to it; the Settings
 * tab's sidebar in a wide window carries the wordmark and the way between pages.
 */
@Composable
internal fun Page(title: String?, wide: Boolean, onBack: (() -> Unit)? = null, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = AtriumSpace.ScreenGutter)) {
        Column(Modifier.widthIn(max = PageWidth).fillMaxWidth()) {
            if (!wide) Box(Modifier.padding(top = AtriumSpace.ScreenTop)) { Wordmark() } else Spacer(Modifier.height(AtriumSpace.ScreenTop))
            if (onBack != null && !wide) {
                Spacer(Modifier.height(12.dp))
                ToolButton("← Settings", id = "page.back", onClick = onBack)
            }
            if (title != null) PaperText(title, AtriumType.Hero, weight = FontWeight.Bold, modifier = Modifier.padding(top = 24.dp, bottom = 8.dp))
            content()
            Spacer(Modifier.height(32.dp))
        }
    }
}

/** A small heading over a group on a page: "SOUND". */
@Composable
internal fun Section(title: String) {
    Spacer(Modifier.height(28.dp))
    PaperText(title.uppercase(), AtriumType.Caption, AtriumTokens.current.textMuted, FontWeight.SemiBold, spacing = 2f)
    Spacer(Modifier.height(10.dp))
}

/** How wide a page's content is drawn at most (dp). */
private val PageWidth = 760.dp
