/*
    The input messages the phone sends, shaped as serde serializes the Rust enums in
    crates/rc-protocol/src/input.rs (externally tagged). Keep the two in step.
*/

export type MouseButton = "Left" | "Right" | "Middle";

export type NamedKey =
    | "Enter"
    | "Backspace"
    | "Delete"
    | "Tab"
    | "Escape"
    | "Space"
    | "Up"
    | "Down"
    | "Left"
    | "Right"
    | "Home"
    | "End"
    | "PageUp"
    | "PageDown"
    | "Insert"
    | "PrintScreen"
    | "CapsLock"
    | "Meta"
    | "MetaRight"
    | "ShiftLeft"
    | "ShiftRight"
    | "ControlLeft"
    | "ControlRight"
    | "AltLeft"
    | "AltRight"
    | "ContextMenu"
    | "VolumeUp"
    | "VolumeDown"
    | "VolumeMute"
    | "MediaPlayPause"
    | "MediaNext"
    | "MediaPrevious"
    | "ScrollLock"
    | "Pause"
    | "NumLock"
    | "NumpadAdd"
    | "NumpadSubtract"
    | "NumpadMultiply"
    | "NumpadDivide"
    | "NumpadDecimal"
    | "NumpadEnter";

export type Key = NamedKey | { Function: number } | { Char: string } | { NumpadDigit: number };

// Bit flags, as in `Modifiers` on the Rust side.
export const CTRL = 1;
export const ALT = 2;
export const SHIFT = 4;
export const META = 8;

export type InputEvent =
    | { PointerMove: { dx: number; dy: number } }
    | { Scroll: { dx: number; dy: number } }
    | { Button: { button: MouseButton; pressed: boolean } }
    | { Text: { text: string } }
    | { Key: { key: Key; modifiers: number } }
    | { KeyState: { key: Key; pressed: boolean } }
    | "ReleaseAll";

// Limits the PC enforces; anything over them is refused.
export const MAX_POINTER_DELTA = 4096;
export const MAX_SCROLL_DELTA = 120 * 64;
export const MAX_TEXT_CHARS = 256;
export const MAX_EVENTS_PER_CALL = 256;

export function pointerMove(dx: number, dy: number): InputEvent {
    return { PointerMove: { dx, dy } };
}

export function scroll(dx: number, dy: number): InputEvent {
    return { Scroll: { dx, dy } };
}

export function button(which: MouseButton, pressed: boolean): InputEvent {
    return { Button: { button: which, pressed } };
}

export function text(value: string): InputEvent {
    return { Text: { text: value } };
}

// A whole key press: down and up, with the given modifiers held around it.
export function key(value: Key, modifiers = 0): InputEvent {
    return { Key: { key: value, modifiers } };
}

// One half of a key press, so a key can be held like a physical one.
export function keyState(value: Key, pressed: boolean): InputEvent {
    return { KeyState: { key: value, pressed } };
}

// Lets go of every key and mouse button the PC still holds for this phone.
export const RELEASE_ALL: InputEvent = "ReleaseAll";
