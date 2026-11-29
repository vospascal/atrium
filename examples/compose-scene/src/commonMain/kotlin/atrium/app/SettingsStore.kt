package atrium.app

/** Small text settings that outlive the app: preferences on desktop, user defaults on iOS. */
internal interface SettingsStore {
    fun read(key: String): String?
    fun write(key: String, value: String)
}

/** Settings held in memory and nowhere else, for what must read a store and leave the person's own alone. */
internal class ScratchSettings(initial: Map<String, String> = emptyMap()) : SettingsStore {
    private val values = initial.toMutableMap()

    override fun read(key: String): String? = values[key]

    override fun write(key: String, value: String) {
        values[key] = value
    }
}

/** This platform's store. */
internal expect fun platformSettings(): SettingsStore
