package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.DrawScope
import atrium.app.ui.PlanPalette

/**
 * What a feature looks like, laid out once: everything that follows from its kind, outline and seed
 * and from nothing else, in metres. Drawing it again each frame costs only the drawing, and the same
 * feature is the same picture every time. One class per kind, in its own file; [shapeOf] is the one
 * place that names them all.
 */
internal interface FeatureShape {
    /** Where it lies on the ground, in metres: what the map culls and says as a node by. */
    val bounds: Bounds

    /**
     * Where it stacks among the others, low first: washes of water and grass lie under things that
     * stand, and a taller thing is drawn over a lower one.
     */
    val order: Int

    /** Whether it lies flat on the ground, so a shadow is cast over it, not by it. */
    val flat: Boolean

    /**
     * Its mark on the ground round it, drawn over the ground before any feature: lusher grass under a
     * crown, a damp green ring round water. What ties it into the land, so it does not sit on the
     * paper like a sticker. Reaches past [bounds] by at most [FootprintReach] metres.
     */
    fun DrawScope.drawFootprint(look: FeatureLook) {}

    /** Its cast shadow, drawn for every feature before any standing thing is. */
    fun DrawScope.drawShadow(look: FeatureLook) {}

    /** The feature itself. */
    fun DrawScope.draw(look: FeatureLook)
}

/** How far (m) a feature's footprint may reach past its bounds: what the map's culling allows for. */
internal const val FootprintReach = 3f

/** The ranks of [FeatureShape.order]. */
internal object Stacking {
    const val Field = 0
    const val Path = 1
    const val Pond = 2
    const val Stream = 3
    const val Reeds = 4
    const val Fence = 5
    const val Rock = 6
    const val Wood = 7
    const val Hedge = 8
    const val Bush = 9
    const val Tree = 10
}

/**
 * What a frame is drawn with: the view's scale and the way from metres to pixels, the palette of the
 * theme, and the sky. [sway] is how much the wind moves leaves, 0 still to 1 as much as they move;
 * [daylight] how much sun there is for a shadow (0 none, 1 full).
 */
internal class FeatureLook(
    val palette: PlanPalette,
    val pixelsPerMetre: Float,
    /** Pixels in a dp, for lines that are as thin on a dense screen as on a coarse one. */
    val density: Float,
    /** Seconds of sway so far. */
    val clock: Float,
    val sway: Float,
    /** The way the wind blows on screen: a unit vector, y down. */
    val windDirection: Offset,
    val daylight: Float,
    /** Watercolour pigment, blotches and granulation, pinned to the ground; null where none is painted. */
    val pigment: androidx.compose.ui.graphics.Brush? = null,
    /** The same pigment drawn broad, for the ground's slow blotches; null where no ground is painted. */
    val groundPigment: androidx.compose.ui.graphics.Brush? = null,
    private val onScreen: (Float, Float) -> Offset,
) {
    /** Where the ground point [metres] (east, north) is drawn. */
    fun screen(metres: Offset): Offset = onScreen(metres.x, metres.y)

    fun pixels(metres: Float): Float = metres * pixelsPerMetre
}
