package io.github.cresmarmatan.remotecursor.bridge

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.ActivityInfo
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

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

/*
    Native helpers for the Remote Cursor phone app. Each command checks its input,
    because the values come from the app's Rust side and a mistake should turn into
    an error message, never a crash.
*/
@TauriPlugin
class RcAndroidPlugin(private val activity: Activity) : Plugin(activity) {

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
