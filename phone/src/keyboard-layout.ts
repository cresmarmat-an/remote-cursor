/*
    The landscape keyboard, as data: a main block of 15 key units per row, a navigation
    cluster 3 keys wide and a number pad 4 keys wide, each 6 rows tall. Change the look of
    the keyboard here without touching how keys are drawn or sent.
*/

import type { Modifier } from "./key-state";
import type { Key } from "./protocol";

export type CapAction = { kind: "key"; key: Key; media?: MediaAlternative } | { kind: "modifier"; name: Modifier };

// Lock keys whose light shows the PC's own state.
export type LockLight = "capsLock" | "numLock" | "scrollLock";

// What a function key does while Fn is on.
export interface MediaAlternative {
    label: string;
    key: Key;
}

export interface Cap {
    label: string;
    // The character Shift gives, shown small above the label.
    shifted?: string;
    action: CapAction;
    light?: LockLight;
}

// A cap placed on a grid: columns and rows start at 1, as in CSS grid lines.
export interface PlacedCap {
    cap: Cap;
    column: number;
    row: number;
    columns: number;
    rows: number;
}

export interface Block {
    columns: number;
    rows: number;
    caps: PlacedCap[];
}

// Main block widths are counted in quarter keys, so 1.25 and 2.25 wide keys fit the grid.
export const QUARTERS_PER_KEY = 4;
export const MAIN_WIDTH_KEYS = 15;
export const ROW_COUNT = 6;

type Slot = { cap: Cap; width: number } | { gap: number };

function press(label: string, key: Key): Cap {
    return { label, action: { kind: "key", key } };
}

function lockKey(label: string, key: Key, light: LockLight): Cap {
    return { label, action: { kind: "key", key }, light };
}

function modifier(label: string, name: Modifier): Cap {
    return { label, action: { kind: "modifier", name } };
}

function char(character: string, shifted?: string): Cap {
    const cap: Cap = { label: character.toUpperCase(), action: { kind: "key", key: { Char: character } } };
    // A space in a shifted string means the key has no shifted character worth showing.
    if (shifted !== undefined && shifted !== " ") {
        cap.shifted = shifted;
    }
    return cap;
}

const MEDIA_BY_FUNCTION: Readonly<Record<number, MediaAlternative>> = {
    1: { label: "Mute", key: "VolumeMute" },
    2: { label: "Vol -", key: "VolumeDown" },
    3: { label: "Vol +", key: "VolumeUp" },
    5: { label: "Prev", key: "MediaPrevious" },
    6: { label: "Play", key: "MediaPlayPause" },
    7: { label: "Next", key: "MediaNext" },
};

function functionKey(number: number): Cap {
    const media = MEDIA_BY_FUNCTION[number];
    const action: CapAction = { kind: "key", key: { Function: number } };
    if (media !== undefined) {
        action.media = media;
    }
    return { label: `F${number}`, action };
}

function one(cap: Cap): Slot {
    return { cap, width: 1 };
}

function wide(cap: Cap, width: number): Slot {
    return { cap, width };
}

function characters(base: string, shifted: string): Slot[] {
    const shiftedCharacters = Array.from(shifted);
    return Array.from(base).map((character, index) => one(char(character, shiftedCharacters[index])));
}

const MAIN_ROWS: readonly (readonly Slot[])[] = [
    [
        one(press("Esc", "Escape")),
        { gap: 1 },
        ...[1, 2, 3, 4].map((number) => one(functionKey(number))),
        { gap: 0.5 },
        ...[5, 6, 7, 8].map((number) => one(functionKey(number))),
        { gap: 0.5 },
        ...[9, 10, 11, 12].map((number) => one(functionKey(number))),
    ],
    [...characters("`1234567890-=", "~!@#$%^&*()_+"), wide(press("Backspace", "Backspace"), 2)],
    [wide(press("Tab", "Tab"), 1.5), ...characters("qwertyuiop[]", "          {}"), wide(char("\\", "|"), 1.5)],
    [
        wide(lockKey("Caps", "CapsLock", "capsLock"), 1.75),
        ...characters("asdfghjkl;'", "         :\""),
        wide(press("Enter", "Enter"), 2.25),
    ],
    [
        wide(modifier("Shift", "ShiftLeft"), 2.25),
        ...characters("zxcvbnm,./", "       <>?"),
        wide(modifier("Shift", "ShiftRight"), 2.75),
    ],
    [
        wide(modifier("Ctrl", "ControlLeft"), 1.25),
        wide(modifier("Win", "Meta"), 1.25),
        wide(modifier("Alt", "AltLeft"), 1.25),
        wide(press("Space", "Space"), 6.25),
        wide(modifier("Alt", "AltRight"), 1.25),
        wide(modifier("Fn", "Fn"), 1.25),
        wide(press("Menu", "ContextMenu"), 1.25),
        wide(modifier("Ctrl", "ControlRight"), 1.25),
    ],
];

export function mainBlock(): Block {
    const caps: PlacedCap[] = [];
    MAIN_ROWS.forEach((slots, index) => {
        let column = 1;
        for (const slot of slots) {
            if ("gap" in slot) {
                column += slot.gap * QUARTERS_PER_KEY;
                continue;
            }
            const columns = slot.width * QUARTERS_PER_KEY;
            caps.push({ cap: slot.cap, column, row: index + 1, columns, rows: 1 });
            column += columns;
        }
    });
    return { columns: MAIN_WIDTH_KEYS * QUARTERS_PER_KEY, rows: ROW_COUNT, caps };
}

function at(cap: Cap, column: number, row: number, columns = 1, rows = 1): PlacedCap {
    return { cap, column, row, columns, rows };
}

export function navigationBlock(): Block {
    return {
        columns: 3,
        rows: ROW_COUNT,
        caps: [
            at(press("PrtSc", "PrintScreen"), 1, 1),
            at(lockKey("ScrLk", "ScrollLock", "scrollLock"), 2, 1),
            at(press("Pause", "Pause"), 3, 1),
            at(press("Ins", "Insert"), 1, 2),
            at(press("Home", "Home"), 2, 2),
            at(press("PgUp", "PageUp"), 3, 2),
            at(press("Del", "Delete"), 1, 3),
            at(press("End", "End"), 2, 3),
            at(press("PgDn", "PageDown"), 3, 3),
            at(press("↑", "Up"), 2, 5),
            at(press("←", "Left"), 1, 6),
            at(press("↓", "Down"), 2, 6),
            at(press("→", "Right"), 3, 6),
        ],
    };
}

function digit(value: number): Cap {
    return { label: String(value), action: { kind: "key", key: { NumpadDigit: value } } };
}

export function numberPadBlock(): Block {
    return {
        columns: 4,
        rows: ROW_COUNT,
        caps: [
            at(lockKey("Num", "NumLock", "numLock"), 1, 2),
            at(press("/", "NumpadDivide"), 2, 2),
            at(press("*", "NumpadMultiply"), 3, 2),
            at(press("-", "NumpadSubtract"), 4, 2),
            at(digit(7), 1, 3),
            at(digit(8), 2, 3),
            at(digit(9), 3, 3),
            at(press("+", "NumpadAdd"), 4, 3, 1, 2),
            at(digit(4), 1, 4),
            at(digit(5), 2, 4),
            at(digit(6), 3, 4),
            at(digit(1), 1, 5),
            at(digit(2), 2, 5),
            at(digit(3), 3, 5),
            at(press("Enter", "NumpadEnter"), 4, 5, 1, 2),
            at(digit(0), 1, 6, 2),
            at(press(".", "NumpadDecimal"), 3, 6),
        ],
    };
}
