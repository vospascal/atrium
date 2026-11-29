package atrium.app

import java.io.File
import java.util.Properties
import java.util.prefs.Preferences

/**
 * Where the desktop app keeps its settings: Java preferences (`atrium/app`), or, when
 * `ATRIUM_PREFERENCES_DIR` names a folder, a file in it, so a run an agent drives, with no one's settings
 * to read and none to leave behind, never touches the person's.
 */
internal actual fun platformSettings(): SettingsStore =
    System.getenv("ATRIUM_PREFERENCES_DIR")?.takeIf { it.isNotBlank() }?.let { FileSettings(File(it)) } ?: JavaPreferences()

private class JavaPreferences : SettingsStore {
    private val node = Preferences.userRoot().node("atrium/app")

    override fun read(key: String): String? = node.get(key, null)

    override fun write(key: String, value: String) = node.put(key, value)
}

/** Settings in `settings.properties` under [directory], made if missing, written at every change. */
internal class FileSettings(private val directory: File) : SettingsStore {
    private val file = File(directory, "settings.properties")
    private val values = Properties().apply { if (file.isFile) file.inputStream().use(::load) }

    @Synchronized
    override fun read(key: String): String? = values.getProperty(key)

    @Synchronized
    override fun write(key: String, value: String) {
        values.setProperty(key, value)
        directory.mkdirs()
        file.outputStream().use { values.store(it, "Atrium app settings") }
    }
}
