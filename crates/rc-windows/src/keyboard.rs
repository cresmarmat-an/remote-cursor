use rc_protocol::LockKeys;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL, VK_NUMLOCK, VK_SCROLL};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETKEYBOARDDELAY, SPI_GETKEYBOARDSPEED,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::repeat::RepeatTiming;

// The repeat delay and speed set in Windows' keyboard settings, or the defaults if unreadable.
pub fn keyboard_repeat() -> RepeatTiming {
    match (
        read_setting(SPI_GETKEYBOARDDELAY),
        read_setting(SPI_GETKEYBOARDSPEED),
    ) {
        (Some(delay), Some(speed)) => RepeatTiming::from_indexes(delay, speed),
        _ => RepeatTiming::DEFAULT,
    }
}

fn read_setting(
    action: windows::Win32::UI::WindowsAndMessaging::SYSTEM_PARAMETERS_INFO_ACTION,
) -> Option<u32> {
    let mut value: u32 = 0;
    // SAFETY: both settings write one u32 through the pointer, which lives for the call.
    let result = unsafe {
        SystemParametersInfoW(
            action,
            0,
            Some((&mut value as *mut u32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    result.ok().map(|()| value)
}

// Whether Caps Lock, Num Lock and Scroll Lock are on. The low bit of GetKeyState is the toggle.
pub fn lock_keys() -> LockKeys {
    let toggled = |key: i32| {
        // SAFETY: GetKeyState only reads the key state for a virtual-key code.
        let state = unsafe { GetKeyState(key) };
        state & 1 != 0
    };
    LockKeys {
        caps_lock: toggled(i32::from(VK_CAPITAL.0)),
        num_lock: toggled(i32::from(VK_NUMLOCK.0)),
        scroll_lock: toggled(i32::from(VK_SCROLL.0)),
    }
}
