use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::{w, PCWSTR};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

// ShellExecuteW reports success with a value above 32; anything lower is an error code.
const SHELL_EXECUTE_OK_ABOVE: isize = 32;
// The documented code for "the user turned down the administrator prompt".
const SE_ERR_ACCESSDENIED: isize = 5;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LaunchError {
    #[error("the installer path has a character Windows can't take")]
    BadPath,
    #[error("the administrator prompt was turned down")]
    Declined,
    #[error("Windows couldn't start the installer (code {0})")]
    Failed(isize),
}

/*
    Starts an installer the way Explorer would on a double-click. The NSIS installer asks
    for administrator rights in its manifest, and only the shell shows that prompt;
    CreateProcess would fail with "elevation required" instead.
*/
pub fn open_installer(path: &Path) -> Result<(), LaunchError> {
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if wide.contains(&0) {
        return Err(LaunchError::BadPath);
    }
    wide.push(0);
    // SAFETY: both strings are NUL-terminated and outlive the call; no window owns the prompt.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = result.0 as isize;
    if code > SHELL_EXECUTE_OK_ABOVE {
        Ok(())
    } else if code == SE_ERR_ACCESSDENIED {
        Err(LaunchError::Declined)
    } else {
        Err(LaunchError::Failed(code))
    }
}
