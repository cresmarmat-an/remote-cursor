use windows::Win32::Foundation::{CloseHandle, HANDLE};

// Closes a Windows handle when dropped, on every return path.
pub(crate) struct OwnedHandle(pub(crate) HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: the handle came from an Open* call that succeeded and is closed only here.
            let _closed = unsafe { CloseHandle(self.0) };
        }
    }
}
