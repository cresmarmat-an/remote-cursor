import { h } from "../../../shared/dom";
import type { ModifierName, StickyModifiers } from "../modifiers";
import { ALT, CTRL, key, META, SHIFT, type InputEvent, type Key } from "../protocol";

type Send = (...events: InputEvent[]) => void;

interface KeySpec {
    label: string;
    key: Key;
    wide?: boolean;
}

interface Shortcut {
    label: string;
    key: Key;
    modifiers: number;
}

const MODIFIER_LABELS: ReadonlyArray<[ModifierName, string]> = [
    ["ctrl", "Ctrl"],
    ["alt", "Alt"],
    ["shift", "Shift"],
    ["meta", "Win"],
];

const BAR_KEYS: readonly KeySpec[] = [
    { label: "Esc", key: "Escape" },
    { label: "Tab", key: "Tab" },
    { label: "←", key: "Left" },
    { label: "↑", key: "Up" },
    { label: "↓", key: "Down" },
    { label: "→", key: "Right" },
    { label: "Bksp", key: "Backspace" },
    { label: "Del", key: "Delete" },
    { label: "Enter", key: "Enter" },
];

const FUNCTION_ROW: readonly KeySpec[] = Array.from({ length: 12 }, (_, index) => ({
    label: `F${index + 1}`,
    key: { Function: index + 1 },
}));

function characterRow(characters: string): KeySpec[] {
    return Array.from(characters).map((character) => ({ label: character, key: { Char: character } }));
}

const LETTER_ROWS: readonly (readonly KeySpec[])[] = [
    characterRow("`1234567890-="),
    characterRow("qwertyuiop[]\\"),
    characterRow("asdfghjkl;'"),
    characterRow("zxcvbnm,./"),
    [{ label: "Space", key: "Space", wide: true }],
];

const NAVIGATION_ROW: readonly KeySpec[] = [
    { label: "Home", key: "Home" },
    { label: "End", key: "End" },
    { label: "PgUp", key: "PageUp" },
    { label: "PgDn", key: "PageDown" },
    { label: "Ins", key: "Insert" },
    { label: "PrtSc", key: "PrintScreen" },
    { label: "Menu", key: "ContextMenu" },
    { label: "Caps", key: "CapsLock" },
    { label: "Win", key: "Meta" },
];

const MEDIA_ROW: readonly KeySpec[] = [
    { label: "Vol -", key: "VolumeDown" },
    { label: "Vol +", key: "VolumeUp" },
    { label: "Mute", key: "VolumeMute" },
    { label: "Prev", key: "MediaPrevious" },
    { label: "Play", key: "MediaPlayPause" },
    { label: "Next", key: "MediaNext" },
];

const SHORTCUTS: readonly Shortcut[] = [
    { label: "Copy", key: { Char: "c" }, modifiers: CTRL },
    { label: "Paste", key: { Char: "v" }, modifiers: CTRL },
    { label: "Cut", key: { Char: "x" }, modifiers: CTRL },
    { label: "Undo", key: { Char: "z" }, modifiers: CTRL },
    { label: "Redo", key: { Char: "y" }, modifiers: CTRL },
    { label: "Select all", key: { Char: "a" }, modifiers: CTRL },
    { label: "Switch app", key: "Tab", modifiers: ALT },
    { label: "Close", key: { Function: 4 }, modifiers: ALT },
    { label: "Desktop", key: { Char: "d" }, modifiers: META },
    { label: "Task Manager", key: "Escape", modifiers: CTRL | SHIFT },
];

/*
    The portrait key bar and its full keyboard panel. They share one set of sticky
    modifiers with the landscape keyboard, so Ctrl on the bar followed by C on the panel
    (or the phone keyboard) sends Ctrl+C.
*/
export class KeyControls {
    private readonly modifierButtons: Array<[ModifierName, HTMLButtonElement]> = [];

    constructor(
        private readonly send: Send,
        private readonly modifiers: StickyModifiers,
    ) {}

    bar(extra: readonly HTMLElement[]): HTMLElement {
        return h("div", { className: "key-bar" }, [
            ...extra,
            ...MODIFIER_LABELS.map(([name, label]) => this.modifierButton(name, label)),
            ...BAR_KEYS.map((spec) => this.keyButton(spec)),
        ]);
    }

    panel(): HTMLElement {
        const row = (specs: readonly KeySpec[], className = "key-row"): HTMLElement =>
            h("div", { className }, specs.map((spec) => this.keyButton(spec)));
        return h("div", { className: "key-panel" }, [
            h("h2", { text: "Keys" }),
            row(FUNCTION_ROW, "key-row scroll"),
            ...LETTER_ROWS.map((specs) => row(specs)),
            row(NAVIGATION_ROW, "key-row scroll"),
            h("h2", { text: "Media" }),
            row(MEDIA_ROW),
            h("h2", { text: "Shortcuts" }),
            h(
                "div",
                { className: "key-row wrap" },
                SHORTCUTS.map((shortcut) =>
                    h("button", {
                        className: "key",
                        text: shortcut.label,
                        onClick: () => this.send(key(shortcut.key, shortcut.modifiers)),
                    }),
                ),
            ),
        ]);
    }

    // Takes the held modifiers for one key press and updates the buttons.
    private takeModifiers(): number {
        const bits = this.modifiers.consume();
        this.refresh();
        return bits;
    }

    // Brings the modifier buttons up to date, such as after a change in the other layout.
    refresh(): void {
        for (const [name, element] of this.modifierButtons) {
            const mode = this.modifiers.mode(name);
            element.classList.toggle("once", mode === "once");
            element.classList.toggle("locked", mode === "locked");
            element.setAttribute("aria-pressed", mode === "off" ? "false" : "true");
        }
    }

    private keyButton(spec: KeySpec): HTMLElement {
        return h("button", {
            className: spec.wide === true ? "key wide" : "key",
            text: spec.label,
            onClick: () => this.send(key(spec.key, this.takeModifiers())),
        });
    }

    private modifierButton(name: ModifierName, label: string): HTMLElement {
        const element = h("button", {
            className: "key modifier",
            text: label,
            onClick: () => {
                this.modifiers.tap(name);
                this.refresh();
            },
        });
        this.modifierButtons.push([name, element]);
        return element;
    }
}
