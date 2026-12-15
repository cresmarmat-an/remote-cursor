import { h } from "../../../shared/dom";
import type { App, ScreenView } from "../app";
import {
    cleanName,
    INPUT_MODES,
    ORIENTATIONS,
    POINTER_SPEED_RANGE,
    SCROLL_SPEED_RANGE,
    type InputMode,
    type Orientation,
    type Settings,
} from "../settings";
import { LAYOUT_PRESETS, type LayoutPreset } from "../layout";
import { CORNERS, CORNER_LABELS } from "../../../shared/corners";
import type { UpdateStatus } from "../updates";

const ORIENTATION_LABELS: Record<Orientation, string> = {
    auto: "Turn with phone",
    landscape: "Sideways",
    portrait: "Upright",
};

const INPUT_MODE_LABELS: Record<InputMode, string> = {
    both: "Keyboard and mouse",
    keyboard: "Keyboard",
    mouse: "Mouse",
};

const LAYOUT_LABELS: Record<LayoutPreset, string> = {
    standard: "Standard",
    typing: "Typing",
    trackpad: "Big trackpad",
    mirrored: "Mirrored",
    custom: "My layout",
};

type Range = { min: number; max: number; step: number };

export function settingsScreen(app: App): ScreenView {
    let draft: Settings = { ...app.settings };

    const save = (): void => app.saveSettings(draft);

    const nameInput = h("input", {
        attrs: { type: "text", maxlength: "64", "aria-label": "Phone name", autocomplete: "off" },
    });
    nameInput.value = draft.phoneName;
    nameInput.addEventListener("change", () => {
        const cleaned = cleanName(nameInput.value);
        if (cleaned !== "") {
            draft = { ...draft, phoneName: cleaned };
            save();
        }
        nameInput.value = draft.phoneName;
    });

    function slider(label: string, range: Range, value: number, apply: (value: number) => void): HTMLElement {
        const output = h("span", { className: "muted", text: `${value.toFixed(2)}x` });
        const input = h("input", {
            attrs: {
                type: "range",
                min: String(range.min),
                max: String(range.max),
                step: String(range.step),
                "aria-label": label,
            },
        });
        input.value = String(value);
        input.addEventListener("input", () => {
            const next = Number(input.value);
            output.textContent = `${next.toFixed(2)}x`;
            apply(next);
            save();
        });
        return h("label", { className: "field" }, [h("span", { className: "row" }, [h("span", { className: "grow", text: label }), output]), input]);
    }

    function toggle(label: string, hint: string, value: boolean, apply: (value: boolean) => void): HTMLElement {
        const input = h("input", { attrs: { type: "checkbox" } });
        input.checked = value;
        input.addEventListener("change", () => {
            apply(input.checked);
            save();
        });
        return h("label", { className: "toggle" }, [
            h("span", { className: "grow" }, [h("span", { text: label }), h("span", { className: "muted small", text: hint })]),
            input,
        ]);
    }

    // One choice of several, drawn as a row of buttons where the chosen one stays pressed.
    function choice<T extends string>(label: string, options: readonly T[], labels: Record<T, string>, value: T, apply: (value: T) => void): HTMLElement {
        const buttons = options.map((option) =>
            h("button", {
                className: "segment",
                text: labels[option],
                attrs: { type: "button", "aria-pressed": String(option === value) },
                onClick: () => {
                    for (const [index, other] of buttons.entries()) {
                        other.setAttribute("aria-pressed", String(options[index] === option));
                    }
                    apply(option);
                    save();
                },
            }),
        );
        return h("div", { className: "field" }, [
            h("span", { text: label }),
            h("div", { className: "segments", attrs: { role: "group", "aria-label": label } }, buttons),
        ]);
    }

    const updateLine = h("p", { className: "muted small", attrs: { role: "status" } });
    const checkButton = h("button", { text: "Check for updates", onClick: () => void app.checkForUpdate() });
    const updateButton = h("button", { className: "primary", text: "Update", onClick: () => void app.installUpdate() });
    const warning = h("p", { className: "notice", attrs: { hidden: "" } });

    function update(): void {
        const status = app.updateStatus;
        updateLine.textContent = updateText(status);
        checkButton.disabled = status.kind === "checking" || status.kind === "downloading";
        updateButton.hidden = !(status.kind === "available" || status.kind === "dismissed" || status.kind === "installFailed");
        warning.hidden = app.settingsWarning === null;
        warning.textContent = app.settingsWarning ?? "";
    }

    const element = h("div", { className: "screen" }, [
        h("header", { className: "bar" }, [
            h("button", { className: "icon-button", text: "Back", onClick: () => app.goBack() }),
            h("h1", { className: "grow", text: "Settings" }),
        ]),
        warning,
        h("div", { className: "settings-grid" }, [
            h("section", { className: "card stack" }, [
                h("h2", { text: "Screen" }),
                choice("Show on the control screen", INPUT_MODES, INPUT_MODE_LABELS, draft.inputMode, (value) => {
                    draft = { ...draft, inputMode: value };
                }),
                choice("Layout", LAYOUT_PRESETS, LAYOUT_LABELS, draft.layoutPreset, (value) => {
                    draft = { ...draft, layoutPreset: value };
                }),
                h("p", {
                    className: "muted small",
                    text: "To make your own, tap the layout button at the top of the control screen and move the panels. Upright and sideways keep their own layouts.",
                }),
                choice("Screen orientation", ORIENTATIONS, ORIENTATION_LABELS, draft.orientation, (value) => {
                    draft = { ...draft, orientation: value };
                }),
                choice("Corners", CORNERS, CORNER_LABELS, draft.corners, (value) => {
                    draft = { ...draft, corners: value };
                }),
            ]),
            h("section", { className: "card stack" }, [
                h("h2", { text: "Trackpad" }),
                slider("Pointer speed", POINTER_SPEED_RANGE, draft.pointerSpeed, (value) => {
                    draft = { ...draft, pointerSpeed: value };
                }),
                slider("Scroll speed", SCROLL_SPEED_RANGE, draft.scrollSpeed, (value) => {
                    draft = { ...draft, scrollSpeed: value };
                }),
                toggle("Natural scrolling", "Content follows your fingers, like on the phone.", draft.naturalScrolling, (value) => {
                    draft = { ...draft, naturalScrolling: value };
                }),
                toggle("Tap to click", "Tap the trackpad to click, or turn off and use the buttons.", draft.tapToClick, (value) => {
                    draft = { ...draft, tapToClick: value };
                }),
                toggle(
                    "Multi-touch gestures",
                    "Two fingers scroll or right-click. Turn off so only one finger counts.",
                    draft.multiTouch,
                    (value) => {
                        draft = { ...draft, multiTouch: value };
                    },
                ),
            ]),
            h("section", { className: "card stack" }, [
                h("h2", { text: "Keyboard" }),
                toggle(
                    "Navigation keys and number pad",
                    "Shown beside the main keys when there is room. Hide them for bigger keys.",
                    draft.showKeypads,
                    (value) => {
                        draft = { ...draft, showKeypads: value };
                    },
                ),
                toggle("Vibrate on press", "A short buzz when a key or mouse button goes down.", draft.vibrate, (value) => {
                    draft = { ...draft, vibrate: value };
                }),
            ]),
            h("section", { className: "card stack" }, [
                h("h2", { text: "This phone" }),
                h("label", { className: "field" }, [h("span", { text: "Name shown on the PC" }), nameInput]),
                h("p", { className: "muted small", text: "A new name shows on the PC the next time you connect." }),
            ]),
            h("section", { className: "card stack" }, [
                h("h2", { text: "Updates" }),
                h("p", { text: `Remote Cursor ${__APP_VERSION__}` }),
                updateLine,
                h("div", { className: "row" }, [updateButton, checkButton]),
            ]),
        ]),
    ]);
    update();
    return { element, update };
}

function updateText(status: UpdateStatus): string {
    switch (status.kind) {
        case "unknown":
            return "The app checks for a new version when it opens.";
        case "checking":
            return "Checking for a new version...";
        case "upToDate":
            return "This is the newest version.";
        case "checkFailed":
            return `The check didn't work: ${status.message}`;
        case "available":
        case "dismissed":
            return `Version ${status.update.version} is out.`;
        case "downloading":
            return `Downloading version ${status.update.version}...`;
        case "needsPermission":
            return "Allow Remote Cursor to install apps on the page that opened, then come back.";
        case "installerOpen":
            return `Confirm version ${status.update.version} in Android's installer.`;
        case "installFailed":
            return `Version ${status.update.version} didn't install: ${status.message}`;
    }
}
