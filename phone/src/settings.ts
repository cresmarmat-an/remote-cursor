/*
    The user's trackpad and keyboard settings, saved on the phone. Anything missing or out
    of range in the saved copy falls back to the default, so a bad save never breaks the app.
*/

export interface Settings {
    phoneName: string;
    pointerSpeed: number;
    scrollSpeed: number;
    naturalScrolling: boolean;
    tapToClick: boolean;
    // Two-finger scroll and two- or three-finger taps. Off means one finger only.
    multiTouch: boolean;
    // Shows the navigation keys and number pad beside the main keys in landscape.
    showKeypads: boolean;
    orientation: Orientation;
    inputMode: InputMode;
}

// What the control screen shows: both, or one of them on the whole screen.
export type InputMode = "both" | "keyboard" | "mouse";
export const INPUT_MODES: readonly InputMode[] = ["both", "keyboard", "mouse"];

// How the screen may turn: with the phone, or held sideways or upright.
export type Orientation = "auto" | "landscape" | "portrait";
export const ORIENTATIONS: readonly Orientation[] = ["auto", "landscape", "portrait"];

export const POINTER_SPEED_RANGE = { min: 0.5, max: 4, step: 0.1 } as const;
export const SCROLL_SPEED_RANGE = { min: 0.25, max: 4, step: 0.25 } as const;
// The PC accepts names up to 64 bytes of UTF-8.
export const MAX_NAME_BYTES = 64;

export function defaultSettings(phoneName: string): Settings {
    return {
        phoneName,
        pointerSpeed: 1.6,
        scrollSpeed: 1,
        naturalScrolling: true,
        tapToClick: true,
        multiTouch: true,
        showKeypads: true,
        orientation: "auto",
        inputMode: "both",
    };
}

export function cleanName(name: string): string {
    // Drop control characters, then trim to the byte limit without cutting a character.
    let cleaned = "";
    let bytes = 0;
    const encoder = new TextEncoder();
    for (const character of Array.from(name.trim())) {
        const code = character.codePointAt(0) ?? 0;
        if (code < 0x20 || (code >= 0x7f && code < 0xa0)) {
            continue;
        }
        const size = encoder.encode(character).length;
        if (bytes + size > MAX_NAME_BYTES) {
            break;
        }
        cleaned += character;
        bytes += size;
    }
    return cleaned;
}

function numberIn(value: unknown, range: { min: number; max: number }, fallback: number): number {
    return typeof value === "number" && Number.isFinite(value) && value >= range.min && value <= range.max
        ? value
        : fallback;
}

function oneOf<T extends string>(options: readonly T[], value: unknown, fallback: T): T {
    return options.find((option) => option === value) ?? fallback;
}

function booleanOr(value: unknown, fallback: boolean): boolean {
    return typeof value === "boolean" ? value : fallback;
}

export function parseSettings(saved: string | null, defaults: Settings): Settings {
    if (saved === null) {
        return defaults;
    }
    let raw: unknown;
    try {
        raw = JSON.parse(saved);
    } catch {
        return defaults;
    }
    if (typeof raw !== "object" || raw === null) {
        return defaults;
    }
    const fields = raw as Record<string, unknown>;
    const name = typeof fields["phoneName"] === "string" ? cleanName(fields["phoneName"]) : "";
    return {
        phoneName: name === "" ? defaults.phoneName : name,
        pointerSpeed: numberIn(fields["pointerSpeed"], POINTER_SPEED_RANGE, defaults.pointerSpeed),
        scrollSpeed: numberIn(fields["scrollSpeed"], SCROLL_SPEED_RANGE, defaults.scrollSpeed),
        naturalScrolling: booleanOr(fields["naturalScrolling"], defaults.naturalScrolling),
        tapToClick: booleanOr(fields["tapToClick"], defaults.tapToClick),
        multiTouch: booleanOr(fields["multiTouch"], defaults.multiTouch),
        showKeypads: booleanOr(fields["showKeypads"], defaults.showKeypads),
        orientation: oneOf(ORIENTATIONS, fields["orientation"], defaults.orientation),
        inputMode: oneOf(INPUT_MODES, fields["inputMode"], defaults.inputMode),
    };
}

/*
    A readable default name from the browser's user agent, such as "Pixel 7" from
    "Mozilla/5.0 (Linux; Android 14; Pixel 7 Build/UQ1A; wv) ...".
*/
export function phoneNameFromUserAgent(userAgent: string): string {
    const match = /Android [^;)]*;\s*([^;)]+?)(?:\s+Build\/[^;)]*)?\s*[;)]/.exec(userAgent);
    const model = cleanName(match?.[1] ?? "");
    // Reduced user agents report the model as just "K".
    if (model.length > 1) {
        return model;
    }
    return /Android/.test(userAgent) ? "Android phone" : "Remote Cursor phone";
}
