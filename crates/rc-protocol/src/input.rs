use serde::{Deserialize, Serialize};

use crate::{MAX_POINTER_DELTA, MAX_SCROLL_DELTA, MAX_TEXT_CHARS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

impl MouseButton {
    pub const ALL: [MouseButton; 3] = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];
}

/*
    Keys the phone can press. The list is platform neutral; each host maps it to its own
    key codes. `Char` names the key that types that character with no modifiers held, such
    as 'c' for the C key; the host finds it on the PC's keyboard layout. `Meta` is the left
    Windows key.
*/
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Key {
    Enter,
    Backspace,
    Delete,
    Tab,
    Escape,
    Space,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    PrintScreen,
    CapsLock,
    Meta,
    ContextMenu,
    VolumeUp,
    VolumeDown,
    VolumeMute,
    MediaPlayPause,
    MediaNext,
    MediaPrevious,
    Function(u8),
    Char(char),
    ScrollLock,
    Pause,
    NumLock,
    // A digit key on the numeric keypad, 0 to 9.
    NumpadDigit(u8),
    NumpadAdd,
    NumpadSubtract,
    NumpadMultiply,
    NumpadDivide,
    NumpadDecimal,
    NumpadEnter,
    ShiftLeft,
    ShiftRight,
    ControlLeft,
    ControlRight,
    AltLeft,
    AltRight,
    MetaRight,
}

impl Key {
    pub const MAX_FUNCTION_KEY: u8 = 24;

    // True for Shift, Ctrl, Alt and Windows on either side.
    pub const fn is_modifier(self) -> bool {
        matches!(
            self,
            Key::ShiftLeft
                | Key::ShiftRight
                | Key::ControlLeft
                | Key::ControlRight
                | Key::AltLeft
                | Key::AltRight
                | Key::Meta
                | Key::MetaRight
        )
    }

    // The modifier bit this key holds, or `NONE` for other keys.
    pub const fn modifier(self) -> Modifiers {
        match self {
            Key::ShiftLeft | Key::ShiftRight => Modifiers::SHIFT,
            Key::ControlLeft | Key::ControlRight => Modifiers::CTRL,
            Key::AltLeft | Key::AltRight => Modifiers::ALT,
            Key::Meta | Key::MetaRight => Modifiers::META,
            _ => Modifiers::NONE,
        }
    }

    fn is_valid(self) -> bool {
        match self {
            Key::Function(number) => (1..=Self::MAX_FUNCTION_KEY).contains(&number),
            Key::Char(character) => !character.is_control(),
            Key::NumpadDigit(digit) => digit <= 9,
            _ => true,
        }
    }
}

// Modifier keys held while a key is pressed, as a bit set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Modifiers(u8);

impl Modifiers {
    pub const NONE: Modifiers = Modifiers(0);
    pub const CTRL: Modifiers = Modifiers(1);
    pub const ALT: Modifiers = Modifiers(1 << 1);
    pub const SHIFT: Modifiers = Modifiers(1 << 2);
    pub const META: Modifiers = Modifiers(1 << 3);
    const KNOWN_BITS: u8 = 0b1111;

    pub const fn union(self, other: Modifiers) -> Modifiers {
        Modifiers(self.0 | other.0)
    }

    // The modifiers in `self` that are not in `other`.
    pub const fn without(self, other: Modifiers) -> Modifiers {
        Modifiers(self.0 & !other.0)
    }

    pub const fn contains(self, other: Modifiers) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    // Returns `None` when `bits` sets a modifier this protocol version does not know.
    pub const fn from_bits(bits: u8) -> Option<Modifiers> {
        if bits & !Self::KNOWN_BITS == 0 {
            Some(Modifiers(bits))
        } else {
            None
        }
    }

    fn is_valid(self) -> bool {
        Self::from_bits(self.0).is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputEvent {
    // Relative pointer movement in screen pixels.
    PointerMove { dx: i32, dy: i32 },
    // Wheel movement in 1/120 notch units; positive `dy` scrolls content up, positive `dx` right.
    Scroll { dx: i32, dy: i32 },
    Button { button: MouseButton, pressed: bool },
    // Characters typed as text, without shortcuts. Control characters are not allowed.
    Text { text: String },
    // One key press and release with the given modifiers held around it.
    Key { key: Key, modifiers: Modifiers },
    /*
        A key going down or coming up, as on a hardware keyboard. The host keeps it down
        until it comes up, repeats it while held and lets go of it when the phone leaves.
    */
    KeyState { key: Key, pressed: bool },
    // Lets go of every key and mouse button the host is holding for this phone.
    ReleaseAll,
}

impl InputEvent {
    // True when every field is within the limits the protocol allows.
    pub fn is_valid(&self) -> bool {
        match self {
            InputEvent::PointerMove { dx, dy } => {
                within(*dx, MAX_POINTER_DELTA) && within(*dy, MAX_POINTER_DELTA)
            }
            InputEvent::Scroll { dx, dy } => {
                within(*dx, MAX_SCROLL_DELTA) && within(*dy, MAX_SCROLL_DELTA)
            }
            InputEvent::Button { .. } => true,
            InputEvent::Text { text } => is_valid_text(text),
            InputEvent::Key { key, modifiers } => key.is_valid() && modifiers.is_valid(),
            InputEvent::KeyState { key, .. } => key.is_valid(),
            InputEvent::ReleaseAll => true,
        }
    }
}

fn within(value: i32, limit: i32) -> bool {
    (-limit..=limit).contains(&value)
}

fn is_valid_text(text: &str) -> bool {
    let mut count = 0usize;
    for character in text.chars() {
        if character.is_control() {
            return false;
        }
        count += 1;
        if count > MAX_TEXT_CHARS {
            return false;
        }
    }
    count > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_reject_unknown_bits() {
        assert_eq!(Modifiers::from_bits(0b1_0000), None);
        assert_eq!(
            Modifiers::from_bits(0b0101),
            Some(Modifiers::CTRL.union(Modifiers::SHIFT))
        );
    }

    #[test]
    fn modifiers_union_and_contains() {
        let held = Modifiers::CTRL.union(Modifiers::ALT);
        assert!(held.contains(Modifiers::CTRL));
        assert!(held.contains(Modifiers::ALT));
        assert!(!held.contains(Modifiers::SHIFT));
        assert!(Modifiers::NONE.is_empty());
        assert_eq!(held.without(Modifiers::CTRL), Modifiers::ALT);
        assert_eq!(held.without(Modifiers::SHIFT), held);
    }

    #[test]
    fn modifier_keys_know_their_bit() {
        assert_eq!(Key::ShiftLeft.modifier(), Modifiers::SHIFT);
        assert_eq!(Key::ShiftRight.modifier(), Modifiers::SHIFT);
        assert_eq!(Key::ControlRight.modifier(), Modifiers::CTRL);
        assert_eq!(Key::AltRight.modifier(), Modifiers::ALT);
        assert_eq!(Key::Meta.modifier(), Modifiers::META);
        assert_eq!(Key::MetaRight.modifier(), Modifiers::META);
        assert_eq!(Key::Char('a').modifier(), Modifiers::NONE);
        assert!(Key::AltLeft.is_modifier());
        assert!(!Key::CapsLock.is_modifier());
    }

    #[test]
    fn pointer_bounds_are_inclusive() {
        let at_limit = InputEvent::PointerMove {
            dx: MAX_POINTER_DELTA,
            dy: -MAX_POINTER_DELTA,
        };
        let past_limit = InputEvent::PointerMove {
            dx: MAX_POINTER_DELTA + 1,
            dy: 0,
        };
        assert!(at_limit.is_valid());
        assert!(!past_limit.is_valid());
    }

    #[test]
    fn scroll_bounds() {
        assert!(InputEvent::Scroll {
            dx: 0,
            dy: MAX_SCROLL_DELTA
        }
        .is_valid());
        assert!(!InputEvent::Scroll {
            dx: i32::MIN,
            dy: 0
        }
        .is_valid());
    }

    #[test]
    fn text_rules() {
        let valid = |text: &str| {
            InputEvent::Text {
                text: text.to_owned(),
            }
            .is_valid()
        };
        assert!(valid("héllo wörld 👋"));
        assert!(!valid(""));
        assert!(!valid("line\nbreak"));
        assert!(!valid("\u{7f}"));
        assert!(valid(&"a".repeat(MAX_TEXT_CHARS)));
        assert!(!valid(&"a".repeat(MAX_TEXT_CHARS + 1)));
        // The limit counts characters, not bytes.
        assert!(valid(&"é".repeat(MAX_TEXT_CHARS)));
    }

    #[test]
    fn key_rules() {
        let valid = |key: Key| {
            InputEvent::Key {
                key,
                modifiers: Modifiers::NONE,
            }
            .is_valid()
        };
        assert!(valid(Key::Function(1)));
        assert!(valid(Key::Function(Key::MAX_FUNCTION_KEY)));
        assert!(!valid(Key::Function(0)));
        assert!(!valid(Key::Function(Key::MAX_FUNCTION_KEY + 1)));
        assert!(valid(Key::Char('c')));
        assert!(!valid(Key::Char('\u{1b}')));
        assert!(valid(Key::NumpadDigit(0)));
        assert!(valid(Key::NumpadDigit(9)));
        assert!(!valid(Key::NumpadDigit(10)));
        let state = |key: Key| InputEvent::KeyState { key, pressed: true }.is_valid();
        assert!(state(Key::ShiftRight));
        assert!(state(Key::Char('a')));
        assert!(!state(Key::Char('\n')));
        assert!(!state(Key::Function(0)));
        assert!(InputEvent::ReleaseAll.is_valid());
        let bad_modifiers = InputEvent::Key {
            key: Key::Enter,
            modifiers: Modifiers(0xff),
        };
        assert!(!bad_modifiers.is_valid());
    }
}
