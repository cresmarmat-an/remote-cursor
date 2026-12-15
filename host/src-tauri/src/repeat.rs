use std::time::{Duration, Instant};

use rc_protocol::{InputEvent, Key};
use rc_windows::RepeatTiming;

// A held key stops repeating once the phone has been silent this long; it pings every two seconds.
pub const SILENCE_LIMIT: Duration = Duration::from_secs(3);

/*
    Repeats a held key the way a hardware keyboard does: after the repeat delay the last
    key pressed goes down again at the repeat rate until it comes up, another key goes
    down or everything is let go of. Windows does not repeat keys that apps press, so the
    host has to.
*/
#[derive(Debug)]
pub struct Repeater {
    timing: RepeatTiming,
    active: Option<(Key, Instant)>,
}

impl Repeater {
    pub fn new(timing: RepeatTiming) -> Repeater {
        Repeater {
            timing,
            active: None,
        }
    }

    // Updates what repeats after `event` was applied at `now`.
    pub fn observe(&mut self, event: &InputEvent, now: Instant) {
        match event {
            InputEvent::KeyState { key, pressed: true } if repeats(*key) => {
                self.active = Some((*key, now + self.timing.delay));
            }
            // Modifiers going down leave the repeat alone, as on a real keyboard.
            InputEvent::KeyState { key, pressed: true } if key.is_modifier() => {}
            InputEvent::KeyState { pressed: true, .. }
            | InputEvent::Key { .. }
            | InputEvent::ReleaseAll => self.active = None,
            InputEvent::KeyState {
                key,
                pressed: false,
            } => {
                if self.active.is_some_and(|(active, _)| active == *key) {
                    self.active = None;
                }
            }
            InputEvent::PointerMove { .. }
            | InputEvent::Scroll { .. }
            | InputEvent::Button { .. }
            | InputEvent::Text { .. } => {}
        }
    }

    // When the next repeat is due, if a key is repeating.
    pub fn due(&self) -> Option<Instant> {
        self.active.map(|(_, at)| at)
    }

    // The press to send now, if one is due, and schedules the one after it.
    pub fn fire(&mut self, now: Instant) -> Option<InputEvent> {
        let (key, at) = self.active?;
        if now < at {
            return None;
        }
        // Waking late should not cause a burst of repeats to catch up.
        self.active = Some((key, now + self.timing.interval));
        Some(InputEvent::KeyState { key, pressed: true })
    }

    pub fn stop(&mut self) {
        self.active = None;
    }
}

// Lock keys toggle and modifiers only hold; media keys that skip tracks would skip many.
fn repeats(key: Key) -> bool {
    !key.is_modifier()
        && !matches!(
            key,
            Key::CapsLock
                | Key::NumLock
                | Key::ScrollLock
                | Key::PrintScreen
                | Key::Pause
                | Key::MediaPlayPause
                | Key::MediaNext
                | Key::MediaPrevious
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMING: RepeatTiming = RepeatTiming {
        delay: Duration::from_millis(500),
        interval: Duration::from_millis(40),
    };

    fn down(key: Key) -> InputEvent {
        InputEvent::KeyState { key, pressed: true }
    }

    fn up(key: Key) -> InputEvent {
        InputEvent::KeyState {
            key,
            pressed: false,
        }
    }

    #[test]
    fn held_key_repeats_after_the_delay_then_at_the_rate() {
        let start = Instant::now();
        let mut repeater = Repeater::new(TIMING);
        repeater.observe(&down(Key::Char('a')), start);
        assert_eq!(repeater.due(), Some(start + TIMING.delay));
        assert_eq!(repeater.fire(start + Duration::from_millis(499)), None);
        let first = start + TIMING.delay;
        assert_eq!(repeater.fire(first), Some(down(Key::Char('a'))));
        assert_eq!(repeater.due(), Some(first + TIMING.interval));
        repeater.observe(&up(Key::Char('a')), first);
        assert_eq!(repeater.due(), None);
    }

    #[test]
    fn only_the_last_key_repeats_and_modifiers_do_not_interrupt() {
        let start = Instant::now();
        let mut repeater = Repeater::new(TIMING);
        repeater.observe(&down(Key::Char('a')), start);
        repeater.observe(&down(Key::Char('b')), start);
        repeater.observe(&up(Key::Char('a')), start);
        assert!(repeater.due().is_some());
        repeater.observe(&down(Key::ShiftLeft), start);
        assert!(repeater.due().is_some());
        assert_eq!(
            repeater.fire(start + TIMING.delay),
            Some(down(Key::Char('b')))
        );
    }

    #[test]
    fn modifiers_and_lock_keys_never_repeat() {
        let start = Instant::now();
        let mut repeater = Repeater::new(TIMING);
        for key in [
            Key::ShiftRight,
            Key::CapsLock,
            Key::NumLock,
            Key::MediaPlayPause,
        ] {
            repeater.observe(&down(key), start);
            assert_eq!(repeater.due(), None);
        }
    }

    #[test]
    fn other_keys_and_release_all_stop_the_repeat() {
        let start = Instant::now();
        let mut repeater = Repeater::new(TIMING);
        repeater.observe(&down(Key::Enter), start);
        repeater.observe(&down(Key::CapsLock), start);
        assert_eq!(repeater.due(), None);
        repeater.observe(&down(Key::Enter), start);
        repeater.observe(&InputEvent::ReleaseAll, start);
        assert_eq!(repeater.due(), None);
        repeater.observe(&down(Key::Enter), start);
        repeater.stop();
        assert_eq!(repeater.fire(start + Duration::from_secs(5)), None);
    }

    #[test]
    fn late_wakeups_do_not_burst() {
        let start = Instant::now();
        let mut repeater = Repeater::new(TIMING);
        repeater.observe(&down(Key::Space), start);
        let late = start + Duration::from_secs(2);
        assert!(repeater.fire(late).is_some());
        assert_eq!(repeater.fire(late), None);
    }
}
