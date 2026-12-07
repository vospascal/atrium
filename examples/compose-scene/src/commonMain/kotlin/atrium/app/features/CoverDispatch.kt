package atrium.app.features

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.DrawScope
import atrium.engine.Cover
import kotlin.random.Random

/** How one cover fills a field, clipped to its outline; laid out once from the field's random numbers. */
internal interface CoverDrawing {
    fun DrawScope.draw(look: FeatureLook)
}

/** The one place each cover is named: its drawing for the field [outline] (metres). */
internal fun coverDrawing(cover: Cover, outline: List<Offset>, random: Random): CoverDrawing = when (cover) {
    Cover.MEADOW -> coverMeadow(outline, random)
    Cover.CROP -> coverCrop(outline, random)
    Cover.HAY -> coverHay(outline, random)
    Cover.PASTURE -> coverPasture(outline, random)
    Cover.DAMP -> coverDamp(outline, random)
    Cover.ROUGH -> coverRough(outline, random)
    Cover.HEATH -> coverHeath(outline, random)
}
