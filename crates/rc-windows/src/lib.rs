/*
    Everything the Remote Cursor host needs from Windows: injecting mouse and keyboard
    input, telling whether the window in front runs as administrator, telling whether
    the PC is on a network that Windows Firewall treats as public, and starting an
    update's installer.

    The key table is plain data and builds on every platform so it can be tested anywhere;
    the rest only exists on Windows.
*/

mod keymap;

pub use keymap::{key_target, modifier_keys, KeyTarget, VirtualKey};

#[cfg(windows)]
mod foreground;
#[cfg(windows)]
mod handle;
#[cfg(windows)]
mod input;
#[cfg(windows)]
mod launch;
#[cfg(windows)]
mod network;

#[cfg(windows)]
pub use foreground::foreground_window_is_protected;
#[cfg(windows)]
pub use input::{InputError, WindowsInput};
#[cfg(windows)]
pub use launch::{open_installer, LaunchError};
#[cfg(windows)]
pub use network::{connected_to_public_network, NetworkCheckError};
