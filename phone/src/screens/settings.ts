import { h } from "../../../shared/dom";
import type { App, ScreenView } from "../app";
import { cleanName, POINTER_SPEED_RANGE, SCROLL_SPEED_RANGE, type Settings } from "../settings";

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

    const element = h("div", { className: "screen" }, [
        h("header", { className: "bar" }, [
            h("button", { className: "icon-button", text: "Back", onClick: () => app.goBack() }),
            h("h1", { className: "grow", text: "Settings" }),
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
        ]),
        h("section", { className: "card stack" }, [
            h("h2", { text: "Keyboard" }),
            toggle(
                "Navigation keys and number pad",
                "Shown beside the main keys when the phone is sideways. Hide them for bigger keys.",
                draft.showKeypads,
                (value) => {
                    draft = { ...draft, showKeypads: value };
                },
            ),
        ]),
        h("section", { className: "card stack" }, [
            h("h2", { text: "This phone" }),
            h("label", { className: "field" }, [h("span", { text: "Name shown on the PC" }), nameInput]),
            h("p", { className: "muted small", text: "A new name shows on the PC the next time you connect." }),
        ]),
        h("p", { className: "muted small center", text: `Remote Cursor ${__APP_VERSION__}` }),
    ]);
    return { element };
}
