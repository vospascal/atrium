package atrium.app.features

import androidx.compose.ui.geometry.Offset
import atrium.engine.FeatureDescription
import atrium.engine.FeatureKind

/**
 * The one place that names every kind: the compiler refuses a kind the engine adds that is not drawn
 * here, and each body lives in the kind's own file. A hedge, a fence or a stream is told the scene's
 * [paths], so it can leave a stile or a ford where one crosses it.
 */
internal fun shapeOf(feature: FeatureDescription, paths: List<List<Offset>> = emptyList()): FeatureShape = when (feature.kind) {
    FeatureKind.TREE -> treeShape(feature)
    FeatureKind.BUSH -> bushShape(feature)
    FeatureKind.ROCK -> rockShape(feature)
    FeatureKind.HEDGE -> hedgeShape(feature, paths)
    FeatureKind.FENCE -> fenceShape(feature, paths)
    FeatureKind.STREAM -> streamShape(feature, paths)
    FeatureKind.PATH -> pathShape(feature)
    FeatureKind.POND -> pondShape(feature)
    FeatureKind.REEDS -> reedsShape(feature)
    FeatureKind.FIELD -> fieldShape(feature)
    FeatureKind.WOOD -> woodShape(feature)
}
