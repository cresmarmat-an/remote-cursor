/*
    Turns what the phone's own keyboard did to a hidden text field into key presses for
    the PC. The field is compared before and after each change: removed characters become
    Backspace presses and added characters become typed text. This works the same for
    plain typing, autocorrect, swipe typing and voice input.
*/

import { key, MAX_TEXT_CHARS, text, type InputEvent } from "./protocol";

export interface TextChange {
    // Characters removed from the end of the old text.
    removed: number;
    inserted: string;
}

// Compares by Unicode code point, so an emoji is never split in half.
export function diffText(before: string, after: string): TextChange {
    const old = Array.from(before);
    const next = Array.from(after);
    let shared = 0;
    while (shared < old.length && shared < next.length && old[shared] === next[shared]) {
        shared += 1;
    }
    return { removed: old.length - shared, inserted: next.slice(shared).join("") };
}

// Backspaces for what was removed, then the new text, with line breaks and tabs as keys.
export function changeToEvents(change: TextChange): InputEvent[] {
    const events: InputEvent[] = [];
    for (let index = 0; index < change.removed; index += 1) {
        events.push(key("Backspace"));
    }
    let run: string[] = [];
    const flush = (): void => {
        for (let start = 0; start < run.length; start += MAX_TEXT_CHARS) {
            events.push(text(run.slice(start, start + MAX_TEXT_CHARS).join("")));
        }
        run = [];
    };
    for (const character of Array.from(change.inserted)) {
        if (character === "\n" || character === "\r") {
            flush();
            events.push(key("Enter"));
        } else if (character === "\t") {
            flush();
            events.push(key("Tab"));
        } else if (isControl(character)) {
            // Other control characters have no meaning here; the PC would refuse them.
            continue;
        } else {
            run.push(character);
        }
    }
    flush();
    return events;
}

function isControl(character: string): boolean {
    const code = character.codePointAt(0) ?? 0;
    return code < 0x20 || (code >= 0x7f && code < 0xa0);
}

/*
    Applies held modifiers (from the key bar) to typed input: the first key or character
    carries them, so Ctrl then "c" on the phone keyboard sends Ctrl+C. Returns the events
    unchanged when no modifier is held.
*/
export function applyModifiers(events: readonly InputEvent[], bits: number): InputEvent[] {
    const [first, ...rest] = events;
    if (bits === 0 || typeof first !== "object") {
        return [...events];
    }
    if ("Key" in first) {
        return [key(first.Key.key, first.Key.modifiers | bits), ...rest];
    }
    if ("Text" in first) {
        const [character, ...remaining] = Array.from(first.Text.text);
        if (character === undefined) {
            return [...events];
        }
        const modified = key({ Char: character }, bits);
        return remaining.length > 0 ? [modified, text(remaining.join("")), ...rest] : [modified, ...rest];
    }
    return [...events];
}
