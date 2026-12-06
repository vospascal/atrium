package atrium.app.player

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import atrium.engine.NetworkReceiver
import atrium.engine.ReceiverLayout
import atrium.engine.networkReceivers
import atrium.engine.pairReceiverFinish
import atrium.engine.pairReceiverStart
import atrium.engine.receiverAtAddress
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** How long a search listens to the network (s): the receivers seen so far answer in about 1.2 s. */
internal const val ReceiverListening = 3.0

/**
 * The AirPlay and Google Cast receivers last found on the local network, and the pairing of the ones
 * that ask for a PIN. A search listens for [ReceiverListening] seconds off the UI thread; [find] is what
 * listens, which a test replaces, and so are [start] and [finish], the two halves of a pairing, and [ask],
 * which asks a receiver at an address the network does not announce (each talks to the receiver, so each
 * runs off the UI thread too). Which receiver the sound goes to is Now playing's
 * Play on (`OutputSettings.playOn`): this says which there are, what each can be sent and whether it is paired.
 */
@Stable
internal class ReceiverSearch(
    var find: (Double) -> List<NetworkReceiver> = { networkReceivers(it) },
    var start: (String) -> Unit = { pairReceiverStart(it) },
    var finish: (String, String) -> Unit = { address, pin -> pairReceiverFinish(address, pin) },
    var ask: (String) -> NetworkReceiver = { receiverAtAddress(it) },
) {
    /** What the last search found; null before the first. */
    var found by mutableStateOf<List<NetworkReceiver>?>(null)
        private set
    var searching by mutableStateOf(false)
        private set
    /** Why the last search could not listen; null when it could. */
    var failure by mutableStateOf<String?>(null)
        private set
    /** The pairing under way, if one is: a receiver shows its PIN, so a second would confuse which PIN is asked for. */
    var pairing by mutableStateOf<Pairing?>(null)
        private set
    /** Why the last pairing did not work, and for which receiver; null once one is begun. */
    var pairingFailure by mutableStateOf<PairingFailure?>(null)
        private set
    /** Whether a receiver is being asked at an address. */
    var asking by mutableStateOf(false)
        private set
    /** Why the last address asked did not answer as a receiver; null once another is asked. */
    var askFailure by mutableStateOf<String?>(null)
        private set

    /**
     * Ask the receiver at [address] ("192.168.1.3") what it is, for a network where receivers do not announce
     * themselves; it is added to [found] (and to every later search, by the engine) and returned. Null when nothing
     * answered there as a receiver, and [askFailure] says why.
     */
    suspend fun askAt(address: String): NetworkReceiver? {
        if (asking) return null
        asking = true
        askFailure = null
        return try {
            val receiver = withContext(Dispatchers.Default) { ask(address.trim()) }
            found = found.orEmpty().filter { it.address != receiver.address } + receiver
            receiver
        } catch (refused: Exception) {
            askFailure = refused.message ?: "Nothing answered at $address."
            null
        } finally {
            asking = false
        }
    }

    /** Forget why the last address did not answer, as a new one is about to be typed. */
    fun clearAskFailure() {
        askFailure = null
    }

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

    /** Ask the receiver at [address] to show a PIN; [finishPairing] takes it. */
    suspend fun beginPairing(address: String) {
        if (pairing != null) return
        pairingFailure = null
        pairing = Pairing(address, PairingStage.ASKING)
        try {
            withContext(Dispatchers.Default) { start(address) }
            pairing = Pairing(address, PairingStage.PIN_SHOWN)
        } catch (refused: Exception) {
            pairingFailure = PairingFailure(address, refused.message ?: "The receiver did not answer.")
            pairing = null
        }
    }

    /**
     * Give the receiver at [address] the [pin] it shows, and say whether it was accepted. The pairing is kept on
     * disk by the engine, so a search after it (made here) finds the receiver paired. A wrong PIN ends the
     * pairing: the receiver shows a new one when it is begun again.
     */
    suspend fun finishPairing(address: String, pin: String): Boolean {
        if (pairing?.address != address || pairing?.stage != PairingStage.PIN_SHOWN) return false
        pairing = Pairing(address, PairingStage.FINISHING)
        return try {
            withContext(Dispatchers.Default) { finish(address, pin.trim()) }
            pairing = null
            search()
            true
        } catch (refused: Exception) {
            pairingFailure = PairingFailure(address, refused.message ?: "The receiver did not accept that PIN.")
            pairing = null
            false
        }
    }

    /** Give up the pairing under way; the receiver stops showing its PIN by itself. */
    fun cancelPairing() {
        pairing = null
    }
}

/** A pairing under way with the receiver at [address], and how far it is. */
internal data class Pairing(val address: String, val stage: PairingStage)

internal enum class PairingStage {
    /** Waiting for the receiver to show its PIN. */
    ASKING,

    /** The receiver shows a PIN; waiting for it to be typed. */
    PIN_SHOWN,

    /** The PIN is being checked. */
    FINISHING,
}

/** Why pairing with the receiver at [address] did not work. */
internal data class PairingFailure(val address: String, val reason: String)

/** "5.1", "4.1", "2.0". */
internal val ReceiverLayout.label: String
    get() = when (this) {
        ReceiverLayout.FIVE_ONE -> "5.1"
        ReceiverLayout.FOUR_ONE -> "4.1"
        ReceiverLayout.STEREO -> "2.0"
    }
