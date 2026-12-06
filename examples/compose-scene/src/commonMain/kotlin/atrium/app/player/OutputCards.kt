package atrium.app.player

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import atrium.app.editor.ToolButton
import atrium.app.session.OutputSettings
import atrium.app.session.PlayOn
import atrium.app.session.Session
import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType
import atrium.app.ui.DropdownCard
import atrium.app.ui.MenuDivider
import atrium.app.ui.MenuItem
import atrium.app.ui.PaperField
import atrium.app.ui.PaperText
import atrium.app.ui.Sheet
import atrium.app.ui.node
import atrium.engine.ListeningSetup
import atrium.engine.NetworkReceiver
import atrium.engine.ReceiverProtocol
import kotlinx.coroutines.launch

/** What Now playing asks about before it does something: pair a receiver, or cast in stereo. */
internal sealed interface OutputPrompt {
    /** A receiver the network does not announce, asked for by its address, typed here. */
    data object AddByAddress : OutputPrompt

    /** A receiver that asks for a PIN and is not paired (an Apple TV, or a speaker whose flags say so): its PIN is typed here. */
    class PairReceiver(val receiver: NetworkReceiver) : OutputPrompt

    /** A receiver that takes stereo only was picked for a layout it cannot carry: [confirm] casts in stereo. */
    class CastInStereo(val receiver: String, val setup: String, val confirm: () -> Unit) : OutputPrompt
}

/**
 * Now playing's two choices side by side: **Play on** (this computer, or a receiver found on the network) and
 * **Listening setup** (the saved ones). They are chosen apart and never reach into each other: the setup says
 * how it sounds, play on says where it goes. Everything can be chosen with nothing playing; it is then kept for
 * the next scene. While a scene plays a choice builds it again, which takes a moment: the cards say so. The
 * engine's refusal, or why a receiver that did not answer plays on this computer, is written under them.
 * [onPrompt] opens what must be asked first: the PIN of a receiver that asks for one and is not paired, and the question
 * before a layout is cast in stereo.
 */
@Composable
internal fun OutputCards(session: Session, onPrompt: (OutputPrompt) -> Unit, modifier: Modifier = Modifier) {
    val output = session.output
    val search = output.receivers
    val scope = rememberCoroutineScope()
    val muted = AtriumTokens.current.textMuted
    Column(modifier) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            DropdownCard(
                "Play on", if (output.switching) "Switching…" else output.playOn?.name ?: "This computer", id = "output.playon",
                modifier = Modifier.weight(1f),
                onOpen = { if (search.found == null) scope.launch { search.search() } },
            ) { close ->
                MenuItem(
                    "This computer", selected = output.playOn == null, id = "output.playon.here",
                    onClick = { close(); output.chooseReceiver(null) },
                )
                val found = search.found.orEmpty()
                output.playOn?.takeIf { chosen -> found.none { it.address == chosen.address } }?.let { chosen ->
                    MenuItem(chosen.name, selected = true, caption = "Not found now", id = "output.playon.${chosen.address}", onClick = close)
                }
                if (found.isNotEmpty()) MenuDivider()
                found.forEach { receiver ->
                    val castable = receiver.protocol != ReceiverProtocol.CAST
                    MenuItem(
                        receiver.name,
                        selected = output.playOn?.address == receiver.address,
                        enabled = castable,
                        caption = receiverCaption(receiver),
                        reason = "Sending to Google Cast is not built yet.".takeIf { !castable },
                        id = "output.playon.${receiver.address}",
                        name = receiver.name,
                        onClick = { close(); chooseReceiver(output, receiver, onPrompt) },
                    )
                }
                MenuDivider()
                when {
                    search.searching -> MenuItem("Looking…", enabled = false, reason = "Listening to the network for a few seconds.", id = "output.playon.look", onClick = {})
                    else -> MenuItem(
                        if (search.found == null) "Look for receivers" else "Look again", id = "output.playon.look",
                        onClick = { scope.launch { search.search() } },
                    )
                }
                MenuItem(
                    "Add by address…", id = "output.playon.address",
                    reason = "For a receiver this network does not announce: type its IP address.",
                    onClick = { close(); onPrompt(OutputPrompt.AddByAddress) },
                )
                val note = search.failure ?: (
                    "No receiver answered. If there are some on this network, allow this app in System Settings → " +
                        "Privacy & Security → Local Network, or add one by its address."
                    ).takeIf { search.found?.isEmpty() == true }
                if (note != null) PaperText(note, AtriumType.Label, muted, modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp).width(300.dp).node(id = "output.playon.note"))
            }
            DropdownCard(
                "Listening setup", output.selected.name, id = "output.setup",
                modifier = Modifier.weight(1f),
            ) { close ->
                output.setups.forEach { setup ->
                    MenuItem(
                        setup.name, selected = setup.name == output.selected.name,
                        caption = setupSummary(setup, inUse = false), id = "output.setup.${setup.name}", name = setup.name,
                        onClick = { close(); scope.launch { chooseSetup(output, setup, onPrompt) } },
                    )
                }
            }
        }
        val failure = output.failure.takeIf { session.engine != null }
        if (failure != null) {
            Spacer(Modifier.height(8.dp))
            PaperText(failure, AtriumType.Caption, AtriumTokens.current.textError, modifier = Modifier.node(id = "output.note"))
        }
    }
}

/**
 * Send the sound to [receiver]: one that asks for a PIN and is not paired asks for it first; a receiver that takes
 * stereo only, for a layout it cannot carry, asks before the setup is cast as its front pair; otherwise it goes
 * at once. The setup itself is never changed.
 */
internal fun chooseReceiver(output: OutputSettings, receiver: NetworkReceiver, onPrompt: (OutputPrompt) -> Unit) {
    val setup = output.selected
    when {
        receiver.pairsWithPin && !receiver.paired -> onPrompt(OutputPrompt.PairReceiver(receiver))
        needsStereoAsk(receiver, setup) ->
            onPrompt(OutputPrompt.CastInStereo(receiver.name, setup.name) { output.chooseReceiver(PlayOn(receiver)) })
        else -> output.chooseReceiver(PlayOn(receiver))
    }
}

/**
 * Choose [setup]: with the sound going to a receiver that takes stereo only, and a layout it cannot carry, ask first.
 * A receiver chosen in an earlier run is not known until the network was asked, so it is asked then.
 */
private suspend fun chooseSetup(output: OutputSettings, setup: ListeningSetup, onPrompt: (OutputPrompt) -> Unit) {
    val chosen = output.playOn
    if (chosen != null && output.receivers.found == null) output.receivers.search()
    val receiver = chosen?.let { output.receivers.found?.firstOrNull { it.address == chosen.address } }
    if (receiver != null && needsStereoAsk(receiver, setup)) {
        onPrompt(OutputPrompt.CastInStereo(receiver.name, setup.name) { output.choose(setup) })
    } else {
        output.choose(setup)
    }
}

/**
 * The question or the PIN prompt [prompt] stands for, as a dialog over the player; [onDone] closes it. A cast in
 * stereo is **Cast in stereo** or **Cancel**; pairing asks the receiver for its PIN as the dialog opens, and
 * once it is paired the receiver is chosen as if it had been all along.
 */
@Composable
internal fun OutputPromptSheet(prompt: OutputPrompt, session: Session, onPrompt: (OutputPrompt) -> Unit, onDone: () -> Unit) {
    when (prompt) {
        is OutputPrompt.CastInStereo -> ConfirmSheet(
            stereoAsk(prompt.receiver, prompt.setup), null, "Cast in stereo", idPrefix = "output.ask",
            onConfirm = { prompt.confirm(); onDone() }, onCancel = onDone,
        )
        is OutputPrompt.PairReceiver -> PairSheet(prompt.receiver, session, onPrompt, onDone)
        OutputPrompt.AddByAddress -> AddressSheet(session, onPrompt, onDone)
    }
}

/**
 * A receiver asked for by its address, for a network where it does not announce itself (a blocked multicast, a
 * VPN, another subnet). Once it answers it is listed in Play on and chosen, as if it had been found; one that asks
 * for a PIN goes on to ask for it.
 */
@Composable
private fun AddressSheet(session: Session, onPrompt: (OutputPrompt) -> Unit, onDone: () -> Unit) {
    val search = session.output.receivers
    val scope = rememberCoroutineScope()
    val muted = AtriumTokens.current.textMuted
    var address by remember { mutableStateOf("") }
    LaunchedEffect(Unit) { search.clearAskFailure() }
    Sheet(width = 440.dp) {
        PaperText("Add a receiver by address", AtriumType.Headline, weight = FontWeight.Bold)
        Spacer(Modifier.height(8.dp))
        PaperText(
            "Type the receiver's IP address, as its own settings or your router show it, such as 192.168.1.3.",
            AtriumType.BodyLarge, muted,
        )
        Spacer(Modifier.height(12.dp))
        PaperField(
            address,
            onValueChange = { address = it.filter { letter -> letter.isLetterOrDigit() || letter in ".:[]" }.take(MaxAddressLength) },
            id = "output.address.field",
            name = "Receiver address",
            modifier = Modifier.width(240.dp),
        )
        search.askFailure?.let {
            Spacer(Modifier.height(10.dp))
            PaperText(it, AtriumType.Caption, AtriumTokens.current.textError, modifier = Modifier.node(id = "output.address.failure"))
        }
        Spacer(Modifier.height(20.dp))
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Spacer(Modifier.weight(1f))
            ToolButton("Cancel", id = "output.address.cancel", onClick = onDone)
            ToolButton(
                if (search.asking) "Asking…" else "Add", strong = true, id = "output.address.add",
                enabled = address.isNotBlank() && !search.asking,
                hint = "Type an address first".takeIf { address.isBlank() },
            ) {
                scope.launch {
                    val receiver = search.askAt(address) ?: return@launch
                    onDone()
                    chooseReceiver(session.output, receiver, onPrompt)
                }
            }
        }
    }
}

/** The longest address typed: an IPv6 address in brackets with a port. */
private const val MaxAddressLength = 47

/** A dialog that asks [question] and is answered by [confirm] or Cancel; [body] is a few words more. Its nodes are `[idPrefix].confirm` and `.cancel`. */
@Composable
internal fun ConfirmSheet(question: String, body: String?, confirm: String, idPrefix: String, onConfirm: () -> Unit, onCancel: () -> Unit, enabled: Boolean = true) {
    Sheet(width = 440.dp) {
        PaperText(question, AtriumType.Headline, weight = FontWeight.Bold, modifier = Modifier.node(id = "$idPrefix.question"))
        if (body != null) {
            Spacer(Modifier.height(8.dp))
            PaperText(body, AtriumType.BodyLarge, AtriumTokens.current.textMuted)
        }
        Spacer(Modifier.height(20.dp))
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Spacer(Modifier.weight(1f))
            ToolButton("Cancel", id = "$idPrefix.cancel", onClick = onCancel)
            ToolButton(confirm, strong = true, enabled = enabled, id = "$idPrefix.confirm", onClick = onConfirm)
        }
    }
}

/**
 * Pairing with a receiver that asks for a PIN: an Apple TV shows it on its screen; a speaker without one has the PIN
 * set in its own app. Either way it is typed here, once: the pairing is kept.
 */
@Composable
private fun PairSheet(receiver: NetworkReceiver, session: Session, onPrompt: (OutputPrompt) -> Unit, onDone: () -> Unit) {
    val search = session.output.receivers
    val scope = rememberCoroutineScope()
    val muted = AtriumTokens.current.textMuted
    val pairing = search.pairing?.takeIf { it.address == receiver.address }
    var pin by remember { mutableStateOf("") }
    LaunchedEffect(receiver.address) { search.beginPairing(receiver.address) }
    Sheet(width = 440.dp) {
        PaperText("Pair ${receiver.name}", AtriumType.Headline, weight = FontWeight.Bold)
        Spacer(Modifier.height(8.dp))
        when {
            pairing == null -> PaperText(
                "${receiver.name} must be paired once before the sound can go to it.",
                AtriumType.BodyLarge, muted,
            )
            pairing.stage == PairingStage.ASKING -> PaperText("Asking ${receiver.name} for a PIN…", AtriumType.BodyLarge, muted)
            else -> PaperText(
                "Type the PIN ${receiver.name} shows on its screen, or the one set for it in its own app.",
                AtriumType.BodyLarge, muted,
            )
        }
        if (pairing != null && pairing.stage != PairingStage.ASKING) {
            Spacer(Modifier.height(12.dp))
            PaperField(
                pin,
                onValueChange = { pin = it.filter(Char::isDigit).take(PinLength) },
                id = "output.pair.pin",
                name = "PIN for ${receiver.name}",
                modifier = Modifier.width(140.dp),
                keyboardType = KeyboardType.NumberPassword,
            )
        }
        search.pairingFailure?.takeIf { it.address == receiver.address }?.let {
            Spacer(Modifier.height(10.dp))
            PaperText(it.reason, AtriumType.Caption, AtriumTokens.current.textError, modifier = Modifier.node(id = "output.pair.failure"))
        }
        Spacer(Modifier.height(20.dp))
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Spacer(Modifier.weight(1f))
            ToolButton("Cancel", id = "output.pair.cancel") {
                search.cancelPairing()
                onDone()
            }
            if (pairing == null) {
                ToolButton("Ask for a PIN", id = "output.pair.again") { scope.launch { search.beginPairing(receiver.address) } }
            } else {
                val finishing = pairing.stage == PairingStage.FINISHING
                ToolButton(
                    if (finishing) "Pairing…" else "Pair", strong = true, id = "output.pair.finish", name = "Pair ${receiver.name}",
                    enabled = pin.isNotEmpty() && pairing.stage == PairingStage.PIN_SHOWN,
                    hint = "Type the PIN first".takeIf { pin.isEmpty() && !finishing },
                ) {
                    scope.launch {
                        if (search.finishPairing(receiver.address, pin)) {
                            onDone()
                            // Paired: the receiver as the search finds it now, so the choice is made as if it had been all along.
                            search.found?.firstOrNull { it.address == receiver.address }?.let { chooseReceiver(session.output, it, onPrompt) }
                        }
                    }
                }
            }
        }
    }
}

/** The most digits a PIN has: an Apple TV shows four; a speaker's own app may set more. */
private const val PinLength = 8
