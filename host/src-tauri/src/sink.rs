use std::sync::Arc;

use rc_protocol::{InputEvent, LockKeys};
use rc_windows::RepeatTiming;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct SinkError(pub String);

// Where input from the phone ends up. Windows uses SendInput; tests record the events.
pub trait InputSink: Send {
    fn apply(&mut self, event: &InputEvent) -> Result<(), SinkError>;
    // Lets go of every key and mouse button still held, for when a phone goes away mid-press.
    fn release_all(&mut self) -> Result<(), SinkError>;
}

// Questions about the PC that change what the phone should be told.
pub trait SystemProbe: Send + Sync {
    // True when the window in front will not receive our input.
    fn foreground_protected(&self) -> bool;
    // The PC's own key repeat delay and rate, so held keys feel like its keyboard.
    fn key_repeat(&self) -> RepeatTiming;
    // Which lock keys are on, for the lights on the phone's keyboard.
    fn lock_keys(&self) -> LockKeys;
}

pub type SinkFactory = Arc<dyn Fn() -> Box<dyn InputSink> + Send + Sync>;

#[cfg(windows)]
mod platform {
    use super::*;
    use rc_windows::{foreground_window_is_protected, keyboard_repeat, lock_keys, WindowsInput};

    struct WindowsSink(WindowsInput);

    impl InputSink for WindowsSink {
        fn apply(&mut self, event: &InputEvent) -> Result<(), SinkError> {
            self.0
                .apply(event)
                .map_err(|error| SinkError(error.to_string()))
        }

        fn release_all(&mut self) -> Result<(), SinkError> {
            self.0
                .release_all()
                .map_err(|error| SinkError(error.to_string()))
        }
    }

    pub struct WindowsProbe;

    impl SystemProbe for WindowsProbe {
        fn foreground_protected(&self) -> bool {
            foreground_window_is_protected()
        }

        fn key_repeat(&self) -> RepeatTiming {
            keyboard_repeat()
        }

        fn lock_keys(&self) -> LockKeys {
            lock_keys()
        }
    }

    pub fn sink_factory() -> SinkFactory {
        Arc::new(|| Box::new(WindowsSink(WindowsInput::new())))
    }

    pub fn system_probe() -> Arc<dyn SystemProbe> {
        Arc::new(WindowsProbe)
    }
}

/*
    Other systems build the app for development only. They accept connections but report
    every event as unsupported, so nothing pretends to have moved the pointer.
*/
#[cfg(not(windows))]
mod platform {
    use super::*;

    struct UnsupportedSink;

    impl InputSink for UnsupportedSink {
        fn apply(&mut self, _event: &InputEvent) -> Result<(), SinkError> {
            Err(SinkError("input control only works on Windows".into()))
        }

        fn release_all(&mut self) -> Result<(), SinkError> {
            Ok(())
        }
    }

    struct NoProbe;

    impl SystemProbe for NoProbe {
        fn foreground_protected(&self) -> bool {
            false
        }

        fn key_repeat(&self) -> RepeatTiming {
            RepeatTiming::DEFAULT
        }

        fn lock_keys(&self) -> LockKeys {
            LockKeys::default()
        }
    }

    pub fn sink_factory() -> SinkFactory {
        Arc::new(|| Box::new(UnsupportedSink))
    }

    pub fn system_probe() -> Arc<dyn SystemProbe> {
        Arc::new(NoProbe)
    }
}

pub use platform::{sink_factory, system_probe};
