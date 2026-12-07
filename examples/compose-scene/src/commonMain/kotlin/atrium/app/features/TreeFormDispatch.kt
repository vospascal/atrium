package atrium.app.features

import atrium.engine.FeatureDescription
import atrium.engine.TreeForm

/**
 * The one place that names every form a tree grows in: the compiler refuses a form the engine adds
 * that is not drawn here, and each body lives in its own file. A tree whose scene says nothing is a
 * broadleaf.
 */
internal fun treeShape(feature: FeatureDescription): FeatureShape = when (feature.form ?: TreeForm.BROADLEAF) {
    TreeForm.BROADLEAF -> broadleafShape(feature)
    TreeForm.PINE -> pineShape(feature)
    TreeForm.BIRCH -> birchShape(feature)
}
