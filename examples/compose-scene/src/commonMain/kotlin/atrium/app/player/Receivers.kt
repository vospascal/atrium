package atrium.app.player

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType
import atrium.app.ui.Chip
import atrium.app.ui.PaperText
import atrium.app.ui.node
import atrium.engine.NetworkReceiver
import atrium.engine.ReceiverLayout
import atrium.engine.ReceiverProtocol
import atrium.engine.networkReceivers
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** How long a search listens to the network (s): the receivers seen so far answer in about 1.2 s. */
internal const val ReceiverListening = 3.0

/**
 * The AirPlay and Google Cast receivers last found on the local network. A search listens for
 * [ReceiverListening] seconds off the UI thread; [find] is what listens, which a test replaces.
 * Sending is the session's (`Session.playOn`): this says which there are and what each can be sent.
 */
@Stable
internal class ReceiverSearch(var find: (Double) -> List<NetworkReceiver> = { networkReceivers(it) }) {
    /** What the last search found; null before the first. */
    var found by mutableStateOf<List<NetworkReceiver>?>(null)
        private set
    var searching by mutableStateOf(false)
        private set
    /** Why the last search could not listen; null when it could. */
    var failure by mutableStateOf<String?>(null)
        private set

    suspend fun search() {
        if (searching) return
        searching = true
        try {
            found = withContext(Dispatchers.Default) { find(ReceiverListening) }
            failure = null
        } catch (refused: Exception) {
            failure = refused.message ?: "The local network could not be listened to."
        } finally {
            searching = false
        }
    }
}

/** "5.1", "4.1", "2.0". */
internal val ReceiverLayout.label: String
    get() = when (this) {
        ReceiverLayout.FIVE_ONE -> "5.1"
        ReceiverLayout.FOUR_ONE -> "4.1"
        ReceiverLayout.STEREO -> "2.0"
    }

private val ReceiverProtocol.label: String
    get() = when (this) {
        ReceiverProtocol.AIR_PLAY -> "AirPlay"
        ReceiverProtocol.CAST -> "Google Cast"
    }

/**
 * Where the scene can be sent, for [ReceiverList]: null with no scene playing. [playingOn] is the address it
 * plays on, null for this device; [switchingTo] the one it is being switched to ("" for this device).
 */
internal class ReceiverSending(
    val playingOn: String?,
    val switchingTo: String?,
    val failure: String?,
    val playOn: (String?) -> Unit,
)

/** Settings' list of receivers on the network, with a button that looks again, and with [sending] one that plays on each. */
@Composable
internal fun ReceiverList(search: ReceiverSearch, sending: ReceiverSending?) {
    val scope = rememberCoroutineScope()
    val muted = AtriumTokens.current.textMuted
    Chip(if (search.searching) "Looking…" else if (search.found == null) "Look for receivers" else "Look again", selected = false) {
        scope.launch { search.search() }
    }
    Spacer(Modifier.height(10.dp))
    val found = search.found
    when {
        search.failure != null -> PaperText(search.failure!!, AtriumType.Caption, muted)
        found == null -> PaperText(
            "AirPlay and Google Cast receivers on this network, and what each can be sent: a music input takes " +
                "two channels, a video input (an Apple TV, a Cast device with a picture) passes 5.1 on over HDMI.",
            AtriumType.Caption,
            muted,
        )
        found.isEmpty() -> PaperText(
            "No receiver answered. If there are some on this network, allow this app in System Settings → " +
                "Privacy & Security → Local Network.",
            AtriumType.Caption,
            muted,
        )
        else -> {
            found.forEach { receiver -> ReceiverRow(receiver, sending) }
            when {
                sending == null -> PaperText("Play a scene to send it to a receiver.", AtriumType.Caption, muted)
                sending.playingOn != null -> Chip(
                    if (sending.switchingTo == "") "Coming back…" else "Play on this device",
                    selected = false,
                ) { sending.playOn(null) }
            }
            sending?.failure?.let { PaperText(it, AtriumType.Caption, muted) }
        }
    }
}

@Composable
private fun ReceiverRow(receiver: NetworkReceiver, sending: ReceiverSending?) {
    val muted = AtriumTokens.current.textMuted
    Column(Modifier.padding(bottom = 14.dp).node(id = "receiver." + receiver.address, name = receiver.name, kind = "receiver")) {
        PaperText(receiver.name, AtriumType.BodyLarge, weight = FontWeight.SemiBold)
        PaperText(
            listOfNotNull(receiver.protocol.label, receiver.model, receiver.address).joinToString(" · "),
            AtriumType.Caption,
            muted,
        )
        PaperText(
            receiver.layouts.joinToString(", ") { it.label } + " — " + receiver.reason +
                if (receiver.asksToPair) ". Pairs by AirPlay 2 when sent to, with no PIN." else "",
            AtriumType.Caption,
            muted,
        )
        // Sending to Google Cast is not built yet.
        if (sending != null && receiver.protocol == ReceiverProtocol.AIR_PLAY) {
            Spacer(Modifier.height(6.dp))
            val here = sending.playingOn == receiver.address
            Chip(
                when {
                    sending.switchingTo == receiver.address -> "Connecting…"
                    here -> "Playing here, in stereo"
                    else -> "Play here"
                },
                selected = here,
            ) { sending.playOn(receiver.address) }
        }
    }
}
