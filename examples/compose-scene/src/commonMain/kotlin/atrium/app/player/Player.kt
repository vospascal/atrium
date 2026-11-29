package atrium.app.player

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

import atrium.app.ui.AtriumSpace

import atrium.app.ui.AtriumShape

import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumTheme
import atrium.app.ui.AtriumType

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import atrium.engine.SceneFile
import atrium.app.AgentControl
import atrium.app.ink.InkStill
import atrium.app.ink.LocalInkTint
import atrium.app.ui.Look
import atrium.app.ui.PaperText
import atrium.app.ui.PauseIcon
import atrium.app.ui.PlayIcon
import atrium.app.ui.node
import atrium.app.ui.nodeTheme
import atrium.app.ui.panel
import atrium.app.session.Session
import atrium.app.ui.Wordmark
import atrium.app.ink.plumesFor

private enum class Tab { Home, Scenes, Settings }

/** Choose a scene and listen: Home (now playing), Scenes and Settings over one engine session. */
@Composable
internal fun Player(scenes: Result<List<SceneFile>>, session: Session, look: Look, control: AgentControl?, onEdit: () -> Unit) {
    val list = scenes.getOrNull().orEmpty()
    var tab by remember { mutableStateOf(Tab.Home) }
    var view by remember { mutableStateOf(PlayerView.Zen2) }
    var chosen by remember { mutableStateOf<SceneFile?>(null) }
    val current = session.request?.scene ?: chosen ?: list.firstOrNull()

    fun toggle(scene: SceneFile) {
        if (session.isActive(scene)) {
            session.stop()
        } else {
            chosen = scene
            session.play(scene)
        }
    }

    fun step(by: Int) {
        val from = current ?: return
        if (list.isEmpty()) return
        val index = list.indexOfFirst { it.path == from.path }
        val next = list[(index + by).mod(list.size)]
        chosen = next
        if (session.request != null) session.play(next)
    }

    AtriumTheme(look.appearance) {
        val tint = if (look.monochrome) AtriumTokens.current.monochromeInk else null
        CompositionLocalProvider(LocalInkTint provides tint) {
            val dark = AtriumTokens.current.dark
            Box(Modifier.fillMaxSize().background(AtriumTokens.current.surface).node(id = "screen.player", kind = "screen").semantics { nodeTheme = if (dark) "dark" else "light" }) {
                if (tab == Tab.Home && current != null) {
                    Box(Modifier.fillMaxSize().panel("panel.home")) {
                        NowPlaying(
                            current, session, view, onViewChange = { view = it },
                            onToggle = { toggle(current) }, onStep = ::step,
                        ) {
                            PlayerTabs(tab, onSelect = { tab = it })
                        }
                    }
                } else {
                    Column(Modifier.fillMaxSize()) {
                        Box(Modifier.weight(1f).panel("panel." + tab.name.lowercase())) {
                            when (tab) {
                                Tab.Home -> Box(Modifier.fillMaxSize().padding(AtriumSpace.ScreenGutter)) { Wordmark() }
                                Tab.Scenes -> Scenes(scenes, session, onToggle = ::toggle)
                                Tab.Settings -> Settings(session, look, control, onEdit = onEdit)
                            }
                        }
                        if (current != null) {
                            MiniPlayer(current, session, onToggle = { toggle(current) }, onOpen = { tab = Tab.Home })
                        }
                        PlayerTabs(tab, onSelect = { tab = it })
                    }
                }
            }
        }
    }
}

@Composable
private fun PlayerTabs(selected: Tab, onSelect: (Tab) -> Unit) {
    Box(Modifier.fillMaxWidth().padding(horizontal = 20.dp).height(1.dp).background(AtriumTokens.current.divider))
    Row(Modifier.fillMaxWidth().padding(vertical = 16.dp), horizontalArrangement = Arrangement.SpaceEvenly) {
        Tab.entries.forEach { entry ->
            PaperText(
                entry.name,
                AtriumType.Heading,
                if (entry == selected) AtriumTokens.current.text else AtriumTokens.current.textMuted,
                if (entry == selected) FontWeight.Bold else FontWeight.Normal,
                modifier = Modifier.clickable(role = Role.Tab) { onSelect(entry) }.semantics { this.selected = entry == selected }.padding(horizontal = 12.dp, vertical = 4.dp),
            )
        }
    }
}

/** What a scene is called to anything reading the window: its file's name without the folder and the extension. */
internal fun SceneFile.nodeId(): String = "scene." + path.substringAfterLast('/').substringBeforeLast('.')

/** "Water · Wind · Birds". */
internal fun SceneFile.soundLine(): String = sounds.map { it.name }.distinct().joinToString(" · ")

/** What the session is doing with [scene], in a word or two. */
internal fun Session.stateOf(scene: SceneFile): String = when {
    !isActive(scene) -> "Paused"
    failure != null -> "Did not start"
    engine == null -> "Starting…"
    else -> "Playing"
}

@Composable
private fun MiniPlayer(scene: SceneFile, session: Session, onToggle: () -> Unit, onOpen: () -> Unit) {
    Box(Modifier.fillMaxWidth().padding(horizontal = 20.dp).height(1.dp).background(AtriumTokens.current.divider))
    Row(
        Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = onOpen).node(id = "player.mini", name = scene.title).padding(horizontal = 20.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        InkStill(plumesFor(scene, null, null), Modifier.size(52.dp).clip(RoundedCornerShape(AtriumShape.Thumbnail)).background(AtriumTokens.current.surface))
        Spacer(Modifier.width(14.dp))
        Column(Modifier.weight(1f)) {
            PaperText(scene.title, AtriumType.Subtitle, weight = FontWeight.Bold)
            PaperText(session.stateOf(scene), AtriumType.Body, AtriumTokens.current.textMuted)
        }
        RoundButton(size = 48, onClick = onToggle, name = if (session.isActive(scene)) "Pause" else "Play") {
            if (session.isActive(scene)) PauseIcon(AtriumTokens.current.onControlFill, 20.dp) else PlayIcon(AtriumTokens.current.onControlFill, 20.dp)
        }
    }
}

@Composable
internal fun RoundButton(size: Int, onClick: () -> Unit, name: String? = null, content: @Composable () -> Unit) {
    Box(
        Modifier.size(size.dp).clip(CircleShape).background(AtriumTokens.current.controlFill).clickable(role = Role.Button, onClick = onClick).node(name = name),
        contentAlignment = Alignment.Center,
    ) { content() }
}
