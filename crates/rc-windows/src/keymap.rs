use rc_protocol::{Key, Modifiers};

// A Windows virtual-key code and whether it needs the extended-key flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VirtualKey {
    pub code: u16,
    pub extended: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyTarget {
    Virtual(VirtualKey),
    // A character whose key depends on the keyboard layout, looked up when it is pressed.
    Character(char),
}

const fn plain(code: u16) -> KeyTarget {
    KeyTarget::Virtual(VirtualKey {
        code,
        extended: false,
    })
}

const fn extended(code: u16) -> KeyTarget {
    KeyTarget::Virtual(VirtualKey {
        code,
        extended: true,
    })
}

// Virtual-key codes from WinUser.h.
const VK_BACK: u16 = 0x08;
const VK_TAB: u16 = 0x09;
const VK_RETURN: u16 = 0x0D;
const VK_SHIFT: u16 = 0x10;
const VK_CONTROL: u16 = 0x11;
const VK_MENU: u16 = 0x12;
const VK_PAUSE: u16 = 0x13;
const VK_CAPITAL: u16 = 0x14;
const VK_ESCAPE: u16 = 0x1B;
const VK_SPACE: u16 = 0x20;
const VK_PRIOR: u16 = 0x21;
const VK_NEXT: u16 = 0x22;
const VK_END: u16 = 0x23;
const VK_HOME: u16 = 0x24;
const VK_LEFT: u16 = 0x25;
const VK_UP: u16 = 0x26;
const VK_RIGHT: u16 = 0x27;
const VK_DOWN: u16 = 0x28;
const VK_SNAPSHOT: u16 = 0x2C;
const VK_INSERT: u16 = 0x2D;
const VK_DELETE: u16 = 0x2E;
const VK_LWIN: u16 = 0x5B;
const VK_RWIN: u16 = 0x5C;
const VK_APPS: u16 = 0x5D;
const VK_NUMPAD0: u16 = 0x60;
const VK_MULTIPLY: u16 = 0x6A;
const VK_ADD: u16 = 0x6B;
const VK_SUBTRACT: u16 = 0x6D;
const VK_DECIMAL: u16 = 0x6E;
const VK_DIVIDE: u16 = 0x6F;
const VK_F1: u16 = 0x70;
const VK_NUMLOCK: u16 = 0x90;
const VK_SCROLL: u16 = 0x91;
const VK_LSHIFT: u16 = 0xA0;
const VK_RSHIFT: u16 = 0xA1;
const VK_LCONTROL: u16 = 0xA2;
const VK_RCONTROL: u16 = 0xA3;
const VK_LMENU: u16 = 0xA4;
const VK_RMENU: u16 = 0xA5;
const VK_VOLUME_MUTE: u16 = 0xAD;
const VK_VOLUME_DOWN: u16 = 0xAE;
const VK_VOLUME_UP: u16 = 0xAF;
const VK_MEDIA_NEXT_TRACK: u16 = 0xB0;
const VK_MEDIA_PREV_TRACK: u16 = 0xB1;
const VK_MEDIA_PLAY_PAUSE: u16 = 0xB3;

pub fn key_target(key: Key) -> KeyTarget {
    match key {
        Key::Enter => plain(VK_RETURN),
        Key::Backspace => plain(VK_BACK),
        Key::Tab => plain(VK_TAB),
        Key::Escape => plain(VK_ESCAPE),
        Key::Space => plain(VK_SPACE),
        Key::CapsLock => plain(VK_CAPITAL),
        Key::Delete => extended(VK_DELETE),
        Key::Up => extended(VK_UP),
        Key::Down => extended(VK_DOWN),
        Key::Left => extended(VK_LEFT),
        Key::Right => extended(VK_RIGHT),
        Key::Home => extended(VK_HOME),
        Key::End => extended(VK_END),
        Key::PageUp => extended(VK_PRIOR),
        Key::PageDown => extended(VK_NEXT),
        Key::Insert => extended(VK_INSERT),
        Key::PrintScreen => extended(VK_SNAPSHOT),
        Key::Meta => extended(VK_LWIN),
        Key::ContextMenu => extended(VK_APPS),
        Key::VolumeUp => extended(VK_VOLUME_UP),
        Key::VolumeDown => extended(VK_VOLUME_DOWN),
        Key::VolumeMute => extended(VK_VOLUME_MUTE),
        Key::MediaPlayPause => extended(VK_MEDIA_PLAY_PAUSE),
        Key::MediaNext => extended(VK_MEDIA_NEXT_TRACK),
        Key::MediaPrevious => extended(VK_MEDIA_PREV_TRACK),
        // The protocol limits function keys to 1..=24, which is VK_F1..=VK_F24.
        Key::Function(number) => plain(VK_F1 + u16::from(number.clamp(1, 24)) - 1),
        Key::Char(character) => KeyTarget::Character(character),
        Key::ScrollLock => plain(VK_SCROLL),
        Key::Pause => plain(VK_PAUSE),
        Key::NumLock => extended(VK_NUMLOCK),
        // The protocol limits digits to 0..=9, which is VK_NUMPAD0..=VK_NUMPAD9.
        Key::NumpadDigit(digit) => plain(VK_NUMPAD0 + u16::from(digit.min(9))),
        Key::NumpadAdd => plain(VK_ADD),
        Key::NumpadSubtract => plain(VK_SUBTRACT),
        Key::NumpadMultiply => plain(VK_MULTIPLY),
        Key::NumpadDivide => extended(VK_DIVIDE),
        Key::NumpadDecimal => plain(VK_DECIMAL),
        // The keypad's Enter is the extended form of the main Enter key.
        Key::NumpadEnter => extended(VK_RETURN),
        // Right Ctrl and right Alt are the extended forms of the left ones; Shift has two scan codes.
        Key::ShiftLeft => plain(VK_LSHIFT),
        Key::ShiftRight => plain(VK_RSHIFT),
        Key::ControlLeft => plain(VK_LCONTROL),
        Key::ControlRight => extended(VK_RCONTROL),
        Key::AltLeft => plain(VK_LMENU),
        Key::AltRight => extended(VK_RMENU),
        Key::MetaRight => extended(VK_RWIN),
    }
}

// The modifier a virtual key holds, whichever side it is on; `NONE` for other keys.
pub fn modifier_of(key: VirtualKey) -> Modifiers {
    match key.code {
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT => Modifiers::SHIFT,
        VK_CONTROL | VK_LCONTROL | VK_RCONTROL => Modifiers::CTRL,
        VK_MENU | VK_LMENU | VK_RMENU => Modifiers::ALT,
        VK_LWIN | VK_RWIN => Modifiers::META,
        _ => Modifiers::NONE,
    }
}

// The keys to hold for `modifiers`, in the order they go down.
pub fn modifier_keys(modifiers: Modifiers) -> Vec<VirtualKey> {
    let table = [
        (
            Modifiers::CTRL,
            VirtualKey {
                code: VK_CONTROL,
                extended: false,
            },
        ),
        (
            Modifiers::ALT,
            VirtualKey {
                code: VK_MENU,
                extended: false,
            },
        ),
        (
            Modifiers::SHIFT,
            VirtualKey {
                code: VK_SHIFT,
                extended: false,
            },
        ),
        (
            Modifiers::META,
            VirtualKey {
                code: VK_LWIN,
                extended: true,
            },
        ),
    ];
    table
        .into_iter()
        .filter(|(modifier, _)| modifiers.contains(*modifier))
        .map(|(_, key)| key)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_keys_map_to_f1_through_f24() {
        assert_eq!(key_target(Key::Function(1)), plain(0x70));
        assert_eq!(key_target(Key::Function(12)), plain(0x7B));
        assert_eq!(key_target(Key::Function(24)), plain(0x87));
    }

    #[test]
    fn navigation_keys_are_extended() {
        for key in [Key::Up, Key::Delete, Key::Home, Key::PageDown, Key::Insert] {
            assert!(matches!(
                key_target(key),
                KeyTarget::Virtual(VirtualKey { extended: true, .. })
            ));
        }
        assert_eq!(key_target(Key::Enter), plain(VK_RETURN));
    }

    #[test]
    fn keypad_keys_map_to_their_own_codes() {
        assert_eq!(key_target(Key::NumpadDigit(0)), plain(0x60));
        assert_eq!(key_target(Key::NumpadDigit(9)), plain(0x69));
        assert_eq!(key_target(Key::NumpadEnter), extended(VK_RETURN));
        assert_eq!(key_target(Key::NumpadDivide), extended(0x6F));
        assert_eq!(key_target(Key::NumLock), extended(0x90));
        assert_eq!(key_target(Key::ScrollLock), plain(0x91));
        assert_eq!(key_target(Key::Pause), plain(0x13));
    }

    #[test]
    fn left_and_right_modifiers_are_distinct() {
        assert_eq!(key_target(Key::ShiftLeft), plain(0xA0));
        assert_eq!(key_target(Key::ShiftRight), plain(0xA1));
        assert_eq!(key_target(Key::ControlLeft), plain(0xA2));
        assert_eq!(key_target(Key::ControlRight), extended(0xA3));
        assert_eq!(key_target(Key::AltLeft), plain(0xA4));
        assert_eq!(key_target(Key::AltRight), extended(0xA5));
        assert_eq!(key_target(Key::Meta), extended(0x5B));
        assert_eq!(key_target(Key::MetaRight), extended(0x5C));
    }

    #[test]
    fn modifier_of_covers_both_sides() {
        let bit = |key: Key| match key_target(key) {
            KeyTarget::Virtual(virtual_key) => modifier_of(virtual_key),
            KeyTarget::Character(_) => Modifiers::NONE,
        };
        for key in [
            Key::ShiftLeft,
            Key::ShiftRight,
            Key::ControlLeft,
            Key::ControlRight,
        ] {
            assert_eq!(bit(key), key.modifier());
        }
        for key in [Key::AltLeft, Key::AltRight, Key::Meta, Key::MetaRight] {
            assert_eq!(bit(key), key.modifier());
        }
        assert_eq!(bit(Key::Enter), Modifiers::NONE);
        for held in modifier_keys(
            Modifiers::CTRL
                .union(Modifiers::ALT)
                .union(Modifiers::SHIFT),
        ) {
            assert!(!modifier_of(held).is_empty());
        }
    }

    #[test]
    fn characters_are_left_to_the_layout() {
        assert_eq!(key_target(Key::Char('c')), KeyTarget::Character('c'));
    }

    #[test]
    fn modifier_order_is_ctrl_alt_shift_meta() {
        let all = Modifiers::META
            .union(Modifiers::SHIFT)
            .union(Modifiers::ALT)
            .union(Modifiers::CTRL);
        let codes: Vec<u16> = modifier_keys(all).iter().map(|key| key.code).collect();
        assert_eq!(codes, vec![VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN]);
        assert!(modifier_keys(Modifiers::NONE).is_empty());
    }
}
