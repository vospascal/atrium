package atrium.app

/**
 * How the desktop app was started: the folder of scenes it lists, the port to put the control channel
 * on from the first moment (null leaves it for Settings; 0 picks a free one), and whether every engine
 * starts at volume 0.
 */
internal data class LaunchOptions(val sceneDirectory: String, val controlPort: Int?, val silent: Boolean) {
    companion object {
        /** Relative to the working directory, which the Gradle run task sets to the repository root. */
        const val DefaultSceneDirectory = "scenes"

        /**
         * Read the program arguments and the environment: a folder as the one argument, `--control <port>` (or
         * `--control=<port>`) or else `ATRIUM_CONTROL_PORT` for the channel, `ATRIUM_SILENT=1` for no sound.
         * An argument that cannot be read fails with a reason to show.
         */
        fun read(args: Array<String>, environment: Map<String, String>): LaunchOptions {
            var directory: String? = null
            var port: String? = environment["ATRIUM_CONTROL_PORT"]
            var index = 0
            while (index < args.size) {
                val argument = args[index]
                when {
                    argument == "--control" -> {
                        port = args.getOrNull(++index) ?: throw IllegalArgumentException("--control needs a port (0 picks a free one)")
                    }
                    argument.startsWith("--control=") -> port = argument.removePrefix("--control=")
                    argument.startsWith("--") -> throw IllegalArgumentException("unknown option $argument; the options are --control <port>")
                    directory == null -> directory = argument
                    else -> throw IllegalArgumentException("unexpected argument $argument; the app takes one folder of scenes")
                }
                index++
            }
            val controlPort = port?.takeIf { it.isNotBlank() }?.let { text ->
                text.toIntOrNull()?.takeIf { it in 0..65535 } ?: throw IllegalArgumentException("`$text` is not a port: use 0 to 65535")
            }
            val silent = environment["ATRIUM_SILENT"]?.lowercase() in setOf("1", "true", "yes")
            return LaunchOptions(directory ?: DefaultSceneDirectory, controlPort, silent)
        }
    }
}
