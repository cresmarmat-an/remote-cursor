import { booleanOr, fieldsOf, numberIn, oneOf } from "./parse";

/*
    How the control screen arranges its panels: the keyboard, the trackpad, the scroll
    strip and the mouse buttons. Each orientation has its own arrangement, because what
    fits upright rarely fits sideways. Built-in presets cover the common choices; the
    custom layout is the one the user shapes on the control screen.
*/

export type StripSide = "left" | "right" | "off";
export const STRIP_SIDES: readonly StripSide[] = ["left", "right", "off"];

export type ButtonsPlace = "below" | "above" | "off";
export const BUTTONS_PLACES: readonly ButtonsPlace[] = ["below", "above", "off"];

export interface PanelLayout {
    // With both shown, whether the keyboard sits above the trackpad.
    keyboardFirst: boolean;
    // With both shown, the part of the height the keyboard takes.
    keyboardShare: number;
    // The part of the width the trackpad and its buttons take.
    trackpadWidth: number;
    stripSide: StripSide;
    buttonsPlace: ButtonsPlace;
}

export interface ScreenLayout {
    portrait: PanelLayout;
    landscape: PanelLayout;
}

export type LayoutPreset = "standard" | "typing" | "trackpad" | "mirrored" | "custom";
export const LAYOUT_PRESETS: readonly LayoutPreset[] = ["standard", "typing", "trackpad", "mirrored", "custom"];

// Which way the phone is held, as the layout tells them apart.
export type Facing = keyof ScreenLayout;

export const KEYBOARD_SHARE_RANGE = { min: 0.25, max: 0.75 } as const;
export const TRACKPAD_WIDTH_RANGE = { min: 0.4, max: 1 } as const;

const STANDARD: ScreenLayout = {
    portrait: { keyboardFirst: false, keyboardShare: 0.44, trackpadWidth: 1, stripSide: "left", buttonsPlace: "below" },
    landscape: { keyboardFirst: true, keyboardShare: 0.56, trackpadWidth: 0.5, stripSide: "left", buttonsPlace: "below" },
};

const BUILT_IN: Record<Exclude<LayoutPreset, "custom">, ScreenLayout> = {
    standard: STANDARD,
    typing: {
        portrait: { ...STANDARD.portrait, keyboardShare: 0.6 },
        landscape: { ...STANDARD.landscape, keyboardShare: 0.7, trackpadWidth: 0.42 },
    },
    trackpad: {
        portrait: { ...STANDARD.portrait, keyboardShare: 0.32 },
        landscape: { ...STANDARD.landscape, keyboardShare: 0.42, trackpadWidth: 0.8 },
    },
    mirrored: {
        portrait: { ...STANDARD.portrait, keyboardFirst: true, stripSide: "right" },
        landscape: { ...STANDARD.landscape, keyboardFirst: false, stripSide: "right" },
    },
};

export function defaultCustomLayout(): ScreenLayout {
    return { portrait: { ...STANDARD.portrait }, landscape: { ...STANDARD.landscape } };
}

// The arrangement in use for a preset and the way the phone is held; custom reads the saved one.
export function panelLayout(preset: LayoutPreset, custom: ScreenLayout, facing: Facing): PanelLayout {
    const source = preset === "custom" ? custom : BUILT_IN[preset];
    return { ...source[facing] };
}

// A copy of what a preset shows, as the starting point for a custom layout.
export function screenLayoutOf(preset: LayoutPreset, custom: ScreenLayout): ScreenLayout {
    return { portrait: panelLayout(preset, custom, "portrait"), landscape: panelLayout(preset, custom, "landscape") };
}

/*
    The custom layout after changing the arrangement for one way of holding the phone. A
    built-in preset in use is copied first, so editing starts from what is on screen.
*/
export function withPanel(
    preset: LayoutPreset,
    custom: ScreenLayout,
    facing: Facing,
    edit: (panel: PanelLayout) => PanelLayout,
): ScreenLayout {
    const base = screenLayoutOf(preset, custom);
    return { ...base, [facing]: edit(base[facing]) };
}

// The standard arrangement for one way of holding the phone, for putting a layout back.
export function standardPanel(facing: Facing): PanelLayout {
    return { ...STANDARD[facing] };
}

export function clampShare(value: number): number {
    return clamp(value, KEYBOARD_SHARE_RANGE);
}

export function clampWidth(value: number): number {
    return clamp(value, TRACKPAD_WIDTH_RANGE);
}

// The next option after `current`, wrapping round, for buttons that step through choices.
export function nextOf<T>(options: readonly T[], current: T): T {
    const index = options.indexOf(current);
    return options[(index + 1) % options.length] ?? current;
}

function clamp(value: number, range: { min: number; max: number }): number {
    return Math.min(range.max, Math.max(range.min, value));
}

function parsePanel(value: unknown, fallback: PanelLayout): PanelLayout {
    const fields = fieldsOf(value);
    if (fields === null) {
        return { ...fallback };
    }
    return {
        keyboardFirst: booleanOr(fields["keyboardFirst"], fallback.keyboardFirst),
        keyboardShare: numberIn(fields["keyboardShare"], KEYBOARD_SHARE_RANGE, fallback.keyboardShare),
        trackpadWidth: numberIn(fields["trackpadWidth"], TRACKPAD_WIDTH_RANGE, fallback.trackpadWidth),
        stripSide: oneOf(STRIP_SIDES, fields["stripSide"], fallback.stripSide),
        buttonsPlace: oneOf(BUTTONS_PLACES, fields["buttonsPlace"], fallback.buttonsPlace),
    };
}

// Reads a saved custom layout; anything missing or out of range takes the standard value.
export function parseScreenLayout(value: unknown): ScreenLayout {
    const fallback = defaultCustomLayout();
    const fields = fieldsOf(value);
    if (fields === null) {
        return fallback;
    }
    return {
        portrait: parsePanel(fields["portrait"], fallback.portrait),
        landscape: parsePanel(fields["landscape"], fallback.landscape),
    };
}

export function parsePreset(value: unknown, fallback: LayoutPreset): LayoutPreset {
    return oneOf(LAYOUT_PRESETS, value, fallback);
}
