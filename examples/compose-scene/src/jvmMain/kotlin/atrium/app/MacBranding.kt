package atrium.app

import java.awt.AWTException
import java.awt.Frame
import java.awt.MenuItem
import java.awt.PopupMenu
import java.awt.SystemTray
import java.awt.Taskbar
import java.awt.TrayIcon
import java.awt.image.BaseMultiResolutionImage
import java.awt.image.BufferedImage
import javax.imageio.ImageIO

internal val isMacOS: Boolean
    get() = System.getProperty("os.name").startsWith("Mac")

/** Install the macOS icons for both development runs and the packaged application. */
internal fun installMacBranding(window: Frame, quit: () -> Unit): AutoCloseable? {
    if (!isMacOS) return null

    if (Taskbar.isTaskbarSupported()) {
        val dock = Taskbar.getTaskbar()
        if (dock.isSupported(Taskbar.Feature.ICON_IMAGE)) {
            dock.iconImage = brandingImage("atrium-open-summit-icon.png")
        }
    }

    if (!SystemTray.isSupported()) return null
    val menu = PopupMenu().apply {
        add(MenuItem("Open Atrium").apply {
            addActionListener {
                window.extendedState = window.extendedState and Frame.ICONIFIED.inv()
                window.toFront()
            }
        })
        add(MenuItem("Quit Atrium").apply { addActionListener { quit() } })
    }
    val image = BaseMultiResolutionImage(
        brandingImage("atrium-menubarTemplate.png"),
        brandingImage("atrium-menubarTemplate@2x.png"),
    )
    val icon = TrayIcon(image, "Atrium", menu)
    val tray = SystemTray.getSystemTray()
    try {
        tray.add(icon)
    } catch (unavailable: AWTException) {
        System.err.println("Could not add the Atrium menu-bar icon: ${unavailable.message}")
        return null
    }
    return AutoCloseable { tray.remove(icon) }
}

private fun brandingImage(name: String): BufferedImage =
    checkNotNull(object {}.javaClass.getResource("/branding/$name")) { "Missing Atrium artwork: $name" }
        .openStream().use { ImageIO.read(it) }
