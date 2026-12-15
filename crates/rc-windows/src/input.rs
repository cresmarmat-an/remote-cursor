use rc_protocol::{InputEvent, Key, Modifiers, MouseButton};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, VkKeyScanW, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT,
    KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC,
    MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_WHEEL, MOUSEINPUT, MOUSE_EVENT_FLAGS, VIRTUAL_KEY,
};

use crate::keymap::{key_target, modifier_keys, modifier_of, KeyTarget, VirtualKey};

#[derive(Debug, thiserror::Error)]
pub enum InputError {
    /*
        Windows accepted fewer events than were sent. This happens when another program
        blocks input, for example the lock screen or a full-screen game with raw input.
        Input to administrator windows is dropped without this error; see
        `foreground_window_is_protected`.
    */
    #[error("Windows accepted {accepted} of {sent} input events")]
    Rejected { sent: usize, accepted: u32 },
    #[error("the character {0:?} has no key on this keyboard layout")]
    KeyNotOnLayout(char),
}

// Bits of the VkKeyScanW high byte that say which modifiers the character needs.
const SCAN_SHIFT: u8 = 1;
const SCAN_CTRL: u8 = 2;
const SCAN_ALT: u8 = 4;

/*
    Sends input to Windows through SendInput. Remembers which mouse buttons and keys it
    holds so `release_all` can let go of them when a phone disconnects mid-drag or with a
    key down, and nothing stays stuck on the PC.
*/
#[derive(Debug, Default)]
pub struct WindowsInput {
    held_buttons: [bool; 3],
    // Keys pressed and not yet let go of, in the order they went down. At most one entry per key.
    held_keys: Vec<VirtualKey>,
}

impl WindowsInput {
    pub fn new() -> WindowsInput {
        WindowsInput::default()
    }

    pub fn apply(&mut self, event: &InputEvent) -> Result<(), InputError> {
        match event {
            InputEvent::PointerMove { dx, dy } => send(&[mouse(*dx, *dy, 0, MOUSEEVENTF_MOVE)]),
            InputEvent::Scroll { dx, dy } => self.scroll(*dx, *dy),
            InputEvent::Button { button, pressed } => self.button(*button, *pressed),
            InputEvent::Text { text } => send(&unicode_inputs(text)),
            // Modifiers already held down stay down; pressing them again would let go of them after.
            InputEvent::Key { key, modifiers } => {
                press_key(*key, modifiers.without(self.held_modifiers()))
            }
            InputEvent::KeyState { key, pressed } => self.key_state(*key, *pressed),
            InputEvent::ReleaseAll => self.release_all(),
        }
    }

    // Lets go of every key and mouse button this sink is holding down.
    pub fn release_all(&mut self) -> Result<(), InputError> {
        let releases: Vec<INPUT> = self
            .held_keys
            .iter()
            .rev()
            .map(|key| key_input(*key, true))
            .collect();
        self.held_keys.clear();
        let mut result = send(&releases);
        for button in MouseButton::ALL {
            if self.held_buttons[button_index(button)] {
                if let Err(error) = self.button(button, false) {
                    result = Err(error);
                }
            }
        }
        result
    }

    /*
        Presses or lets go of one key. A press of a key that is already down goes through
        again, which is how a held hardware key repeats. Letting go of a key that is not
        down does nothing.
    */
    fn key_state(&mut self, key: Key, pressed: bool) -> Result<(), InputError> {
        let virtual_key = match key_target(key) {
            KeyTarget::Virtual(virtual_key) => virtual_key,
            // The key that types the character; the modifiers it needs are the person's to hold.
            KeyTarget::Character(character) => match layout_key(character) {
                Some((virtual_key, _)) => virtual_key,
                None if pressed => return Err(InputError::KeyNotOnLayout(character)),
                None => return Ok(()),
            },
        };
        let held = self.held_keys.contains(&virtual_key);
        if !pressed && !held {
            return Ok(());
        }
        send(&[key_input(virtual_key, !pressed)])?;
        if pressed && !held {
            self.held_keys.push(virtual_key);
        } else if !pressed {
            self.held_keys.retain(|existing| *existing != virtual_key);
        }
        Ok(())
    }

    fn held_modifiers(&self) -> Modifiers {
        self.held_keys
            .iter()
            .fold(Modifiers::NONE, |held, key| held.union(modifier_of(*key)))
    }

    fn scroll(&mut self, dx: i32, dy: i32) -> Result<(), InputError> {
        let mut inputs = Vec::with_capacity(2);
        if dy != 0 {
            inputs.push(mouse(0, 0, wheel_data(dy), MOUSEEVENTF_WHEEL));
        }
        if dx != 0 {
            inputs.push(mouse(0, 0, wheel_data(dx), MOUSEEVENTF_HWHEEL));
        }
        send(&inputs)
    }

    fn button(&mut self, button: MouseButton, pressed: bool) -> Result<(), InputError> {
        let flags = match (button, pressed) {
            (MouseButton::Left, true) => MOUSEEVENTF_LEFTDOWN,
            (MouseButton::Left, false) => MOUSEEVENTF_LEFTUP,
            (MouseButton::Right, true) => MOUSEEVENTF_RIGHTDOWN,
            (MouseButton::Right, false) => MOUSEEVENTF_RIGHTUP,
            (MouseButton::Middle, true) => MOUSEEVENTF_MIDDLEDOWN,
            (MouseButton::Middle, false) => MOUSEEVENTF_MIDDLEUP,
        };
        send(&[mouse(0, 0, 0, flags)])?;
        self.held_buttons[button_index(button)] = pressed;
        Ok(())
    }
}

fn button_index(button: MouseButton) -> usize {
    match button {
        MouseButton::Left => 0,
        MouseButton::Right => 1,
        MouseButton::Middle => 2,
    }
}

// SendInput carries wheel amounts in an unsigned field; negative values travel as two's complement.
fn wheel_data(amount: i32) -> u32 {
    amount as u32
}

fn press_key(key: Key, modifiers: Modifiers) -> Result<(), InputError> {
    let (virtual_key, modifiers) = match key_target(key) {
        KeyTarget::Virtual(virtual_key) => (virtual_key, modifiers),
        KeyTarget::Character(character) => match layout_key(character) {
            Some((virtual_key, needed)) => (virtual_key, modifiers.union(needed)),
            // Without modifiers a character can always be typed as Unicode text.
            None if modifiers.is_empty() => {
                return send(&unicode_inputs(character.encode_utf8(&mut [0; 4])));
            }
            None => return Err(InputError::KeyNotOnLayout(character)),
        },
    };
    let held = modifier_keys(modifiers);
    let mut inputs = Vec::with_capacity(held.len() * 2 + 2);
    inputs.extend(held.iter().map(|modifier| key_input(*modifier, false)));
    inputs.push(key_input(virtual_key, false));
    inputs.push(key_input(virtual_key, true));
    inputs.extend(held.iter().rev().map(|modifier| key_input(*modifier, true)));
    send(&inputs)
}

// Finds the key that types `character` on the current layout, and the modifiers it needs.
fn layout_key(character: char) -> Option<(VirtualKey, Modifiers)> {
    let mut units = [0u16; 2];
    let [unit] = character.encode_utf16(&mut units) else {
        return None;
    };
    // SAFETY: VkKeyScanW only reads its argument and the thread's keyboard layout.
    let scan = unsafe { VkKeyScanW(*unit) };
    if scan == -1 {
        return None;
    }
    let [code, shift_state] = (scan as u16).to_le_bytes();
    let mut needed = Modifiers::NONE;
    if shift_state & SCAN_SHIFT != 0 {
        needed = needed.union(Modifiers::SHIFT);
    }
    if shift_state & SCAN_CTRL != 0 {
        needed = needed.union(Modifiers::CTRL);
    }
    if shift_state & SCAN_ALT != 0 {
        needed = needed.union(Modifiers::ALT);
    }
    Some((
        VirtualKey {
            code: u16::from(code),
            extended: false,
        },
        needed,
    ))
}

fn unicode_inputs(text: &str) -> Vec<INPUT> {
    let mut inputs = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        for release in [false, true] {
            let mut flags = KEYEVENTF_UNICODE;
            if release {
                flags |= KEYEVENTF_KEYUP;
            }
            inputs.push(keyboard(VIRTUAL_KEY(0), unit, flags));
        }
    }
    inputs
}

fn key_input(key: VirtualKey, release: bool) -> INPUT {
    // SAFETY: MapVirtualKeyW only reads its arguments and the thread's keyboard layout.
    let scan = unsafe { MapVirtualKeyW(u32::from(key.code), MAPVK_VK_TO_VSC) };
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if key.extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if release {
        flags |= KEYEVENTF_KEYUP;
    }
    // Scan codes fit in 16 bits; a zero means the layout has none, which Windows accepts.
    keyboard(
        VIRTUAL_KEY(key.code),
        u16::try_from(scan).unwrap_or(0),
        flags,
    )
}

fn keyboard(virtual_key: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: virtual_key,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn mouse(dx: i32, dy: i32, data: u32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<(), InputError> {
    if inputs.is_empty() {
        return Ok(());
    }
    // INPUT is a few dozen bytes, so its size always fits in i32.
    let size = std::mem::size_of::<INPUT>() as i32;
    // SAFETY: `inputs` is a valid slice of initialised INPUT values of the size given.
    let accepted = unsafe { SendInput(inputs, size) };
    if accepted as usize == inputs.len() {
        Ok(())
    } else {
        Err(InputError::Rejected {
            sent: inputs.len(),
            accepted,
        })
    }
}
