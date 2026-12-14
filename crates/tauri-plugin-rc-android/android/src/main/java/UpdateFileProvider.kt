package io.github.cresmarmatan.remotecursor.bridge

import androidx.core.content.FileProvider

/*
    A provider class of its own, so the manifest merger keeps it apart from
    the app's androidx FileProvider entry instead of reporting a conflict.
    It only shares downloaded update APKs with Android's installer.
*/
class UpdateFileProvider : FileProvider()
