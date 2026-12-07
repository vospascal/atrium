package atrium.app.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import atrium.app.Point
import atrium.app.features.FeatureLook
import atrium.app.features.FeatureShapes
import atrium.app.features.drawFeatures
import atrium.app.features.paperGrain
import atrium.app.features.pigmentBrush
import atrium.app.features.pigmentTile
import atrium.app.features.groundTile
import atrium.app.session.Session
import atrium.app.ui.PlanPalette
import atrium.app.ui.node
import atrium.engine.FeatureDescription
import atrium.engine.Position
import kotlinx.coroutines.delay
import kotlin.math.max
import kotlin.math.roundToInt
import kotlin.math.sqrt

/**
 * What the weather does to the drawn features: how hard the wind blows and how much daylight there
 * is, each 0 to 1. A scene with no weather (a listening session) is [Still]: no sway, full light.
 */
internal data class Sky(val wind: Float, val daylight: Float) {
    companion object {
        val Still = Sky(0f, 1f)
    }
}

/**
 * The wind and daylight of the playing scene as they are now, asked of the engine four times a second
 * while [active] and rounded to a fiftieth, so an unchanged sky is an equal value and draws nothing again.
 * A scene with no features or no weather asks nothing.
 */
@Composable
internal fun rememberSky(session: Session, active: Boolean): Sky {
    val sky = produceState(Sky.Still, session.engine, active) {
        if (!active) {
            value = Sky.Still
            return@produceState
        }
        while (true) {
            val now = session.conditionsAround(0f, 0f, 1).firstOrNull()
            value = if (now == null) Sky.Still else Sky(rounded(now.wind), rounded(now.daylight))
            delay(SkyInterval)
        }
    }
    return sky.value
}

private fun rounded(value: Float) = (value.coerceIn(0f, 1f) * 50f).roundToInt() / 50f

private const val SkyInterval = 250L

/**
 * The scene's features under the map's own drawing, as watercolour plan: crowns of clumps, water in
 * washes, grass in stipple (`atrium.app.features`). Its own canvas, so what is drawn here is redrawn
 * only when the view, a feature or the sky changes, or the wind moves the leaves, and not at every frame
 * of the rings above. The leaves sway with the wind while the scene plays and hold still when it is
 * paused or the air is calm; the clock is only running then, so a calm map draws nothing by itself.
 */
@Composable
internal fun FeatureLayer(
    features: List<FeatureDescription>,
    frame: MapFrame,
    reach: Float,
    origin: Position,
    sky: Sky,
    windFrom: Float,
    paused: Boolean,
    modifier: Modifier = Modifier,
) {
    val palette = PlanPalette.Light
    val density = LocalDensity.current.density
    val shapes = remember { FeatureShapes() }
    val drawn = remember(features) { shapes.of(features) }
    val paper = remember(palette, density) { paperGrain(palette, density) }
    val pigment = remember(density) { pigmentTile(density) }
    val groundBlotches = remember(density) { groundTile(density) }
    val clock = rememberSwayClock(running = sky.wind > CalmWind && !paused)
    // Clipped: a crown at the edge of the map would otherwise be drawn over the toolbar above it.
    Canvas(modifier.clipToBounds()) {
        val view = frame.view(size, reach)
        val (east, north) = windToward(windFrom)
        val anchor = view.toScreen(Point(-origin.x, -origin.y))
        val look = FeatureLook(palette, view.pixelsPerMetre, density, clock.value, sqrt(sky.wind), Offset(east, -north), sky.daylight, pigmentBrush(pigment, anchor), pigmentBrush(groundBlotches, anchor)) { x, y ->
            view.toScreen(Point(x - origin.x, y - origin.y))
        }
        drawFeatures(drawn, look, paper)
    }
}

/**
 * Seconds of sway, counted only while [running] and then at thirty frames a second at most: a leaf
 * does not need more, and the layer's whole drawing is repeated at each one.
 */
@Composable
private fun rememberSwayClock(running: Boolean): State<Float> = produceState(0f, running) {
    if (!running) return@produceState
    var last = withFrameMillis { it }
    while (true) withFrameMillis { now ->
        if (now - last >= SwayFrameMillis) {
            value += (now - last) / 1000f
            last = now
        }
    }
}

/** A wind under this stirs nothing worth drawing. */
private const val CalmWind = .01f
private const val SwayFrameMillis = 33L

/** The id the map gives the node of a feature, so an agent or a test finds it: `map.feature.oak`. */
internal fun featureNodeId(featureId: String) = "map.feature.$featureId"

/** A feature as the map says it: where its box is drawn (px) and how big. */
internal data class FeatureNode(val id: String, val name: String, val topLeft: Offset, val width: Float, val height: Float)

/**
 * A node for each feature, laid over the box it covers on the map, grown a little where it is small
 * so there is always something to point at. Seen from the map's own scale: [view] and the map's [origin].
 */
internal fun featureNodes(features: List<FeatureDescription>, view: TopDown, origin: Position, least: Float): List<FeatureNode> =
    features.map { feature ->
        val xs = feature.points.map { it.x - origin.x }
        val ys = feature.points.map { it.y - origin.y }
        val low = view.toScreen(Point(xs.min() - feature.size, ys.min() - feature.size))
        val high = view.toScreen(Point(xs.max() + feature.size, ys.max() + feature.size))
        val width = max(kotlin.math.abs(high.x - low.x), least)
        val height = max(kotlin.math.abs(high.y - low.y), least)
        val centre = Offset((low.x + high.x) / 2f, (low.y + high.y) / 2f)
        FeatureNode(featureNodeId(feature.id), feature.name, Offset(centre.x - width / 2f, centre.y - height / 2f), width, height)
    }

/**
 * The nodes of [nodes] over the map. They draw nothing and take no press: the canvas under them does,
 * so a click on a tree is a click on the ground, as it is for a person.
 */
@Composable
internal fun FeatureNodes(nodes: List<FeatureNode>, modifier: Modifier = Modifier) {
    val density = LocalDensity.current.density
    Box(modifier) {
        nodes.forEach { feature ->
            Box(
                Modifier.offset { IntOffset(feature.topLeft.x.roundToInt(), feature.topLeft.y.roundToInt()) }
                    .size((feature.width / density).dp, (feature.height / density).dp)
                    .node(id = feature.id, name = feature.name, kind = "feature"),
            )
        }
    }
}
