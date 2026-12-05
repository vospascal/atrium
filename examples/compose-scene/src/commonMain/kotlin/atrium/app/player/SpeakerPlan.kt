package atrium.app.player

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import atrium.app.editor.drawListener
import atrium.app.editor.drawSpeaker
import atrium.app.ui.AtriumTokens
import atrium.app.ui.AtriumType
import atrium.app.ui.node
import atrium.engine.PlacedSpeaker
import atrium.engine.Room
import atrium.engine.RoomPoint
import atrium.engine.SpeakerChannel
import kotlin.math.PI
import kotlin.math.ceil
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * A room seen from above as the editor draws it: [room] as large as [size] allows, the front wall at the
 * top (the screen side), x to the right. A speaker and the seat are shown where [toScreen] puts them and
 * moved by [toRoom], its inverse.
 */
internal class RoomView(private val size: Size, private val room: Room) {
    val pixelsPerMetre: Float =
        if (room.width <= 0f || room.depth <= 0f) 1f else min((size.width - 2 * Margin) / room.width, (size.height - 2 * Margin) / room.depth).coerceAtLeast(1f)

    private val middle = Offset(size.width / 2f, size.height / 2f)

    fun toScreen(point: RoomPoint): Offset = Offset(middle.x + point.x * pixelsPerMetre, middle.y - point.y * pixelsPerMetre)

    fun toRoom(at: Offset): RoomPoint = RoomPoint((at.x - middle.x) / pixelsPerMetre, (middle.y - at.y) / pixelsPerMetre, 0f)

    /** The room's walls, in px. */
    val walls: Rect
        get() = Rect(
            middle.x - room.width * pixelsPerMetre / 2f,
            middle.y - room.depth * pixelsPerMetre / 2f,
            middle.x + room.width * pixelsPerMetre / 2f,
            middle.y + room.depth * pixelsPerMetre / 2f,
        )

    private companion object {
        /** Space kept round the walls for a speaker standing against one and its name (px). */
        const val Margin = 36f
    }
}

/** What a pointer at a place takes hold of: a speaker, or the seat. */
private sealed interface Held {
    data class Speaker(val channel: SpeakerChannel) : Held
    data object Seat : Held
}

/** The speaker or the seat nearest [at] on [view], within [reach] px, speakers first when two are as near. */
private fun heldAt(speakers: List<PlacedSpeaker>, seat: RoomPoint, view: RoomView, at: Offset, reach: Float): Held? {
    val candidates = speakers.map { Held.Speaker(it.channel) to view.toScreen(it.position) } + (Held.Seat to view.toScreen(seat))
    return candidates.map { (held, place) -> held to (place - at).getDistance() }
        .filter { it.second <= reach }
        .minByOrNull { it.second }?.first
}

/**
 * The floor plan of a listening setup: the room on a grid of metres with its walls named, the seat, and each
 * speaker of the layout as the editor's map draws one, turned toward the seat. The [selected] speaker is
 * filled and has a dashed line to the seat. A press on a speaker selects it ([onSelect]); a drag moves a
 * speaker or the seat, held inside the room ([onMoveSpeaker], [onMoveSeat]). Each is also a node of the window
 * (`setup.editor.speaker.left`, `setup.editor.seat`) centred where it is drawn, so a script that clicks or
 * drags a node goes through the same hit test as a hand.
 */
@Composable
internal fun SpeakerPlan(
    room: Room,
    seat: RoomPoint,
    speakers: List<PlacedSpeaker>,
    selected: SpeakerChannel?,
    onSelect: (SpeakerChannel) -> Unit,
    onMoveSpeaker: (SpeakerChannel, RoomPoint) -> Unit,
    onMoveSeat: (RoomPoint) -> Unit,
    modifier: Modifier = Modifier,
) {
    val tokens = AtriumTokens.current
    val text = rememberTextMeasurer()
    val density = LocalDensity.current.density
    var size by remember { mutableStateOf(IntSize.Zero) }
    val nowSpeakers = rememberUpdatedState(speakers)
    val nowSeat = rememberUpdatedState(seat)
    val nowRoom = rememberUpdatedState(room)
    val select = rememberUpdatedState(onSelect)
    val moveSpeaker = rememberUpdatedState(onMoveSpeaker)
    val moveSeat = rememberUpdatedState(onMoveSeat)
    val view = RoomView(Size(size.width.toFloat(), size.height.toFloat()), room)
    Box(
        modifier.fillMaxWidth().height(PlanHeight).onSizeChanged { size = it }
            .pointerInput(Unit) {
                detectTapGestures { at ->
                    val view = RoomView(Size(this.size.width.toFloat(), this.size.height.toFloat()), nowRoom.value)
                    val held = heldAt(nowSpeakers.value, nowSeat.value, view, at, PickReach * density)
                    if (held is Held.Speaker) select.value(held.channel)
                }
            }
            .pointerInput(Unit) {
                // The place a drag holds is kept where it was grabbed, not jumped to the pointer.
                var grabbed: Held? = null
                var grip = Offset.Zero
                detectDragGestures(
                    onDragStart = { at ->
                        val view = RoomView(Size(this.size.width.toFloat(), this.size.height.toFloat()), nowRoom.value)
                        grabbed = heldAt(nowSpeakers.value, nowSeat.value, view, at, PickReach * density)
                        val place = when (val held = grabbed) {
                            is Held.Speaker -> nowSpeakers.value.firstOrNull { it.channel == held.channel }?.position
                            Held.Seat -> nowSeat.value
                            null -> null
                        }
                        (grabbed as? Held.Speaker)?.let { select.value(it.channel) }
                        grip = place?.let { view.toScreen(it) - at } ?: Offset.Zero
                    },
                    onDragEnd = { grabbed = null },
                    onDragCancel = { grabbed = null },
                ) { change, _ ->
                    val view = RoomView(Size(this.size.width.toFloat(), this.size.height.toFloat()), nowRoom.value)
                    val to = view.toRoom(change.position + grip)
                    when (val held = grabbed) {
                        is Held.Speaker -> moveSpeaker.value(held.channel, to)
                        Held.Seat -> moveSeat.value(to)
                        null -> Unit
                    }
                }
            },
    ) {
        Canvas(Modifier.fillMaxSize()) {
            val walls = view.walls
            drawRect(tokens.surface, walls.topLeft, walls.size)
            // A line for each metre, or each few metres where the room is large, so the grid never turns to a wash.
            val every = ceil(GridSpacing * this.density / view.pixelsPerMetre).toInt().coerceAtLeast(1)
            for (across in 1 until room.width.toInt() + 1) {
                if (across % every != 0) continue
                val x = view.toScreen(RoomPoint(-room.width / 2f + across, 0f, 0f)).x
                if (x < walls.right - 1f) drawLine(tokens.rail, Offset(x, walls.top), Offset(x, walls.bottom), strokeWidth = this.density)
            }
            for (along in 1 until room.depth.toInt() + 1) {
                if (along % every != 0) continue
                val y = view.toScreen(RoomPoint(0f, -room.depth / 2f + along, 0f)).y
                if (y < walls.bottom - 1f) drawLine(tokens.rail, Offset(walls.left, y), Offset(walls.right, y), strokeWidth = this.density)
            }
            drawRect(tokens.text.copy(alpha = .55f), walls.topLeft, walls.size, style = Stroke(width = this.density * 1.2f))
            // The front wall, where the screen is, is the heavy line.
            drawLine(tokens.text, walls.topLeft, walls.topRight, strokeWidth = this.density * 4f)
            val wallLabel = TextStyle(color = tokens.textMuted, fontSize = AtriumType.Annotation)
            val inset = this.density * 6f
            text.measure("FRONT", wallLabel).let { drawText(it, topLeft = Offset(walls.center.x - it.size.width / 2f, walls.top + inset)) }
            text.measure("BACK", wallLabel).let { drawText(it, topLeft = Offset(walls.center.x - it.size.width / 2f, walls.bottom - inset - it.size.height)) }
            text.measure("LEFT", wallLabel).let { label ->
                rotate(-90f, Offset(walls.left + inset + label.size.height / 2f, walls.center.y)) {
                    drawText(label, topLeft = Offset(walls.left + inset + label.size.height / 2f - label.size.width / 2f, walls.center.y - label.size.height / 2f))
                }
            }
            text.measure("RIGHT", wallLabel).let { label ->
                rotate(90f, Offset(walls.right - inset - label.size.height / 2f, walls.center.y)) {
                    drawText(label, topLeft = Offset(walls.right - inset - label.size.height / 2f - label.size.width / 2f, walls.center.y - label.size.height / 2f))
                }
            }
            val seatAt = view.toScreen(seat)
            speakers.firstOrNull { it.channel == selected }?.let { chosen ->
                drawLine(
                    tokens.text, view.toScreen(chosen.position), seatAt,
                    strokeWidth = this.density * 1.2f,
                    pathEffect = PathEffect.dashPathEffect(floatArrayOf(this.density * 6f, this.density * 5f)),
                )
            }
            drawListener(seatAt, (PI / 2).toFloat(), tokens, selected = false)
            speakers.forEach { speaker ->
                drawSpeaker(view.toScreen(speaker.position), seatAt, speaker.channel.shortLabel, inUse = true, level = if (speaker.channel == selected) 1f else 0f, colors = tokens, text = text)
            }
        }
        if (size != IntSize.Zero) {
            speakers.forEach { speaker -> PlanNode(speakerNodeId(speaker.channel), "${speaker.channel.label} speaker", view.toScreen(speaker.position), speaker.channel == selected) }
            PlanNode("setup.editor.seat", "Seat", view.toScreen(seat), null)
        }
    }
}

/** A node of the window centred on [at] (px), drawing nothing and taking no press: the plan under it does. */
@Composable
private fun PlanNode(id: String, name: String, at: Offset, selected: Boolean?) {
    val half = NodeSize.value * LocalDensity.current.density / 2f
    Box(
        Modifier.offset { IntOffset((at.x - half).roundToInt(), (at.y - half).roundToInt()) }
            .size(NodeSize)
            .node(id = id, name = name, kind = "pin", selected = selected),
    )
}

/** The floor plan's height (dp): the room is drawn as large as this and the width allow. */
private val PlanHeight = 320.dp

/** The size of the node over each speaker and the seat (dp): the least a pointer or a finger is asked to hit. */
private val NodeSize = 28.dp

/** How near a speaker or the seat a press or the start of a drag must be to take it (dp). */
private const val PickReach = 22f

/** The nearest the grid's lines are drawn to one another (dp). */
private const val GridSpacing = 14f
