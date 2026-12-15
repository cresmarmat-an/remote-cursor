/*
    Android-only helpers for the Remote Cursor phone app. Tauri's WebView cannot lock
    the screen orientation, hand a downloaded APK to the system installer or tell the
    page how much of the screen the system bars cover, so these run in Kotlin (see
    android/src/main/java). The plugin's Android manifest also
    declares the camera permission that the in-app QR scanner needs. On other
    platforms every call reports that it is not supported.
*/
use serde::{Deserialize, Serialize};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "io.github.cresmarmatan.remotecursor.bridge";
#[cfg(target_os = "android")]
const PLUGIN_CLASS: &str = "RcAndroidPlugin";

// How the phone screen may turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Orientation {
    Auto,
    Landscape,
    Portrait,
}

// What happened when an APK was handed to the system installer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallStart {
    // Android's installer is open and asks the person to confirm.
    Started,
    // The person first has to allow this app to install apps; that settings page is open.
    NeedsPermission,
    // Not running on Android.
    Unsupported,
}

// Space the system bars, camera cutout and on-screen keyboard cover, in CSS pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct SafeArea {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

pub struct RcAndroid<R: Runtime> {
    #[cfg(target_os = "android")]
    handle: tauri::plugin::PluginHandle<R>,
    #[cfg(not(target_os = "android"))]
    runtime: std::marker::PhantomData<fn() -> R>,
}

#[cfg(target_os = "android")]
mod calls {
    use serde::{Deserialize, Serialize};

    #[derive(Serialize)]
    pub struct OrientationArgs {
        pub mode: super::Orientation,
    }

    #[derive(Serialize)]
    pub struct InstallArgs<'a> {
        pub path: &'a str,
    }

    #[derive(Deserialize)]
    pub struct InstallReply {
        pub result: super::InstallStart,
    }
}

impl<R: Runtime> RcAndroid<R> {
    // Locks the screen to one orientation, or lets it follow the phone again.
    pub fn set_orientation(&self, mode: Orientation) -> Result<(), String> {
        #[cfg(target_os = "android")]
        {
            self.handle
                .run_mobile_plugin::<()>("setOrientation", calls::OrientationArgs { mode })
                .map_err(|error| error.to_string())
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = (mode, &self.runtime);
            Ok(())
        }
    }

    // The screen edges the page must keep clear of. Zero where nothing covers the page.
    pub fn safe_area(&self) -> Result<SafeArea, String> {
        #[cfg(target_os = "android")]
        {
            self.handle
                .run_mobile_plugin::<SafeArea>("safeArea", ())
                .map_err(|error| error.to_string())
        }
        #[cfg(not(target_os = "android"))]
        {
            Ok(SafeArea::default())
        }
    }

    // Opens Android's installer for an APK stored in the app's cache folder.
    pub fn install_apk(&self, path: &str) -> Result<InstallStart, String> {
        #[cfg(target_os = "android")]
        {
            self.handle
                .run_mobile_plugin::<calls::InstallReply>("installApk", calls::InstallArgs { path })
                .map(|reply| reply.result)
                .map_err(|error| error.to_string())
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = path;
            Ok(InstallStart::Unsupported)
        }
    }
}

pub trait RcAndroidExt<R: Runtime> {
    fn rc_android(&self) -> &RcAndroid<R>;
}

impl<R: Runtime, T: Manager<R>> RcAndroidExt<R> for T {
    fn rc_android(&self) -> &RcAndroid<R> {
        self.state::<RcAndroid<R>>().inner()
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("rc-android")
        .setup(|app, _api| {
            #[cfg(target_os = "android")]
            let plugin = RcAndroid {
                handle: _api.register_android_plugin(PLUGIN_IDENTIFIER, PLUGIN_CLASS)?,
            };
            #[cfg(not(target_os = "android"))]
            let plugin = RcAndroid::<R> {
                runtime: std::marker::PhantomData,
            };
            app.manage(plugin);
            Ok(())
        })
        .build()
}
