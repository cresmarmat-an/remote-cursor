package io.github.cresmarmatan.remotecursor.bridge

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.ActivityInfo
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.webkit.WebView
import androidx.core.content.FileProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.util.Locale

private const val UPDATES_FOLDER = "updates"
private const val APK_MIME_TYPE = "application/vnd.android.package-archive"

@InvokeArg
class OrientationArgs {
    var mode: String? = null
}

@InvokeArg
class InstallArgs {
    var path: String? = null
}

// Space taken by the status bar, navigation bar, camera cutout and on-screen keyboard, in CSS pixels.
private data class SafeArea(val top: Float, val right: Float, val bottom: Float, val left: Float)

/*
    Native helpers for the Remote Cursor phone app. Each command checks its input,
    because the values come from the app's Rust side and a mistake should turn into
    an error message, never a crash.
*/
@TauriPlugin
class RcAndroidPlugin(private val activity: Activity) : Plugin(activity) {

    @Volatile
    private var currentSafeArea = SafeArea(0f, 0f, 0f, 0f)

    /*
        The app is drawn edge to edge, so the page lies under the system bars and the
        on-screen keyboard. The WebView does not always pass that space on to CSS, so the
        page gets it here as --sys-top, --sys-right, --sys-bottom and --sys-left. The
        insets go on to the WebView unchanged, so its own handling still runs.
    */
    override fun load(webView: WebView) {
        super.load(webView)
        ViewCompat.setOnApplyWindowInsetsListener(webView) { view, insets ->
            val bars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val keyboard = insets.getInsets(WindowInsetsCompat.Type.ime())
            val density = view.resources.displayMetrics.density
            currentSafeArea = SafeArea(
                bars.top / density,
                bars.right / density,
                maxOf(bars.bottom, keyboard.bottom) / density,
                bars.left / density
            )
            applySafeArea(webView)
            ViewCompat.onApplyWindowInsets(view, insets)
        }
        ViewCompat.requestApplyInsets(webView)
    }

    // The page asks once it has loaded, because a push before that is lost.
    @Command
    fun safeArea(invoke: Invoke) {
        val area = currentSafeArea
        val reply = JSObject()
        reply.put("top", area.top.toDouble())
        reply.put("right", area.right.toDouble())
        reply.put("bottom", area.bottom.toDouble())
        reply.put("left", area.left.toDouble())
        invoke.resolve(reply)
    }

    private fun applySafeArea(webView: WebView) {
        val area = currentSafeArea
        val script = String.format(
            Locale.ROOT,
            "(function(s){s.setProperty('--sys-top','%.1fpx');s.setProperty('--sys-right','%.1fpx');" +
                "s.setProperty('--sys-bottom','%.1fpx');s.setProperty('--sys-left','%.1fpx');})" +
                "(document.documentElement.style)",
            area.top, area.right, area.bottom, area.left
        )
        webView.evaluateJavascript(script, null)
    }

    @Command
    fun setOrientation(invoke: Invoke) {
        val requested = when (invoke.parseArgs(OrientationArgs::class.java).mode) {
            "auto" -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            "landscape" -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            "portrait" -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
            else -> {
                invoke.reject("Unknown screen orientation.")
                return
            }
        }
        activity.runOnUiThread {
            activity.requestedOrientation = requested
            invoke.resolve()
        }
    }

    @Command
    fun installApk(invoke: Invoke) {
        val apk = updateFile(invoke.parseArgs(InstallArgs::class.java).path)
        if (apk == null) {
            invoke.reject("The update file is missing.")
            return
        }
        activity.runOnUiThread {
            try {
                invoke.resolve(reply(startInstall(apk)))
            } catch (error: ActivityNotFoundException) {
                invoke.reject("This phone has no app that can install updates.")
            } catch (error: IllegalArgumentException) {
                invoke.reject("The update file could not be shared with the installer.")
            }
        }
    }

    // Only APKs inside the app's own cache/updates folder may be handed to the installer.
    private fun updateFile(path: String?): File? {
        if (path.isNullOrEmpty()) {
            return null
        }
        val folder = File(activity.cacheDir, UPDATES_FOLDER).canonicalFile
        val file = File(path).canonicalFile
        val inside = file.parentFile == folder
        return if (inside && file.isFile && file.name.endsWith(".apk")) file else null
    }

    private fun startInstall(apk: File): String {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
            !activity.packageManager.canRequestPackageInstalls()
        ) {
            val settings = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${activity.packageName}")
            )
            activity.startActivity(settings)
            return "needsPermission"
        }
        val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.updates", apk)
        val install = Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri, APK_MIME_TYPE)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        activity.startActivity(install)
        return "started"
    }

    private fun reply(result: String): JSObject {
        val reply = JSObject()
        reply.put("result", result)
        return reply
    }
}
