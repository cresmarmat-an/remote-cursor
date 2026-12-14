use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::handle::OwnedHandle;

/*
    Tells whether Windows will drop our input to the window in front. Windows blocks input
    from a normal program to a window that runs at a higher integrity level, such as an app
    started as administrator or Task Manager. We compare integrity levels where we may read
    them; when Windows refuses to even let us look, the window is protected too.

    Returns false when there is no window in front or the check fails for another reason,
    since a false alarm would be worse than a missing notice.
*/
pub fn foreground_window_is_protected() -> bool {
    // SAFETY: plain query with no arguments.
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return false;
    }
    let mut process_id = 0u32;
    // SAFETY: `window` is a window handle and `process_id` outlives the call.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process_id)) };
    // SAFETY: plain query with no arguments.
    if process_id == 0 || process_id == unsafe { GetCurrentProcessId() } {
        return false;
    }
    // SAFETY: plain query; the pseudo handle needs no closing.
    let Some(own_level) = integrity_level(unsafe { GetCurrentProcess() }) else {
        return false;
    };
    // SAFETY: OpenProcess has no memory preconditions; the handle is closed by OwnedHandle.
    let process = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) }
    {
        Ok(handle) => OwnedHandle(handle),
        Err(error) => return error.code() == ERROR_ACCESS_DENIED.to_hresult(),
    };
    match integrity_level_or_denied(process.0) {
        LevelCheck::Level(level) => level > own_level,
        LevelCheck::Denied => true,
        LevelCheck::Unknown => false,
    }
}

enum LevelCheck {
    Level(u32),
    Denied,
    Unknown,
}

fn integrity_level(process: HANDLE) -> Option<u32> {
    match integrity_level_or_denied(process) {
        LevelCheck::Level(level) => Some(level),
        LevelCheck::Denied | LevelCheck::Unknown => None,
    }
}

// Reads the mandatory integrity level (the last sub-authority of the label SID).
fn integrity_level_or_denied(process: HANDLE) -> LevelCheck {
    let mut token = HANDLE::default();
    // SAFETY: `token` outlives the call; on success it is closed by OwnedHandle below.
    if let Err(error) = unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } {
        return if error.code() == ERROR_ACCESS_DENIED.to_hresult() {
            LevelCheck::Denied
        } else {
            LevelCheck::Unknown
        };
    }
    let token = OwnedHandle(token);

    let mut needed = 0u32;
    // SAFETY: a size query with no buffer; it fails by design and fills `needed`.
    let _size_query =
        unsafe { GetTokenInformation(token.0, TokenIntegrityLevel, None, 0, &mut needed) };
    if needed == 0 {
        return LevelCheck::Unknown;
    }
    // u64 elements keep the buffer aligned for TOKEN_MANDATORY_LABEL.
    let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
    // SAFETY: the buffer holds at least `needed` bytes and outlives the call.
    let filled = unsafe {
        GetTokenInformation(
            token.0,
            TokenIntegrityLevel,
            Some(buffer.as_mut_ptr().cast()),
            needed,
            &mut needed,
        )
    };
    if filled.is_err() {
        return LevelCheck::Unknown;
    }
    // SAFETY: Windows wrote a TOKEN_MANDATORY_LABEL at the start of the aligned buffer.
    let label = unsafe { &*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>() };
    let sid = label.Label.Sid;
    if sid.is_invalid() {
        return LevelCheck::Unknown;
    }
    // SAFETY: `sid` points into `buffer`, which is still alive, and is a valid SID.
    let count = unsafe { *GetSidSubAuthorityCount(sid) };
    if count == 0 {
        return LevelCheck::Unknown;
    }
    // SAFETY: index count - 1 is within the SID's sub-authorities.
    let level = unsafe { *GetSidSubAuthority(sid, u32::from(count) - 1) };
    LevelCheck::Level(level)
}
