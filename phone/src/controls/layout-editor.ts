import { h } from "../../../shared/dom";
import { icon } from "../../../shared/icons";
import {
    BUTTONS_PLACES,
    clampWidth,
    nextOf,
    STRIP_SIDES,
    TRACKPAD_WIDTH_RANGE,
    type ButtonsPlace,
    type Facing,
    type PanelLayout,
    type StripSide,
} from "../layout";
import type { InputMode } from "../settings";

export interface LayoutEditorActions {
    // Saves a change to the arrangement for the way the phone is held now.
    change(edit: (panel: PanelLayout) => PanelLayout): void;
    // Puts that arrangement back to the standard one.
    reset(): void;
    done(): void;
}

const FACING_NAMES: Record<Facing, string> = {
    portrait: "upright",
    landscape: "sideways",
};

const STRIP_NAMES: Record<StripSide, string> = {
    left: "Scroll: left",
    right: "Scroll: right",
    off: "Scroll: off",
};

const BUTTON_NAMES: Record<ButtonsPlace, string> = {
    below: "Buttons: below",
    above: "Buttons: above",
    off: "Buttons: off",
};

// Slider steps for the trackpad width, as a share of the screen.
const WIDTH_STEP = 0.05;

/*
    The bar that replaces the top of the control screen while the layout is edited. It
    moves the scroll strip and mouse buttons, swaps the keyboard and trackpad, and sets
    the trackpad's width. The bar between the panels sets their heights.
*/
export class LayoutEditor {
    readonly element: HTMLElement;
    private readonly title = h("span", { className: "editor-title" });
    private readonly hint = h("p", { className: "editor-hint" });
    private readonly swapButton: HTMLButtonElement;
    private readonly stripButton: HTMLButtonElement;
    private readonly buttonsButton: HTMLButtonElement;
    private readonly widthField: HTMLElement;
    private readonly widthInput: HTMLInputElement;

    constructor(actions: LayoutEditorActions) {
        const step = (className: string, onClick: () => void): HTMLButtonElement =>
            h("button", { className: `editor-button ${className}`, attrs: { type: "button" }, onClick });

        this.swapButton = step("swap", () => actions.change((panel) => ({ ...panel, keyboardFirst: !panel.keyboardFirst })));
        this.swapButton.append(icon("swap"), h("span", { text: "Swap" }));
        this.stripButton = step("strip", () =>
            actions.change((panel) => ({ ...panel, stripSide: nextOf(STRIP_SIDES, panel.stripSide) })),
        );
        this.buttonsButton = step("buttons", () =>
            actions.change((panel) => ({ ...panel, buttonsPlace: nextOf(BUTTONS_PLACES, panel.buttonsPlace) })),
        );

        this.widthInput = h("input", {
            attrs: {
                type: "range",
                min: String(TRACKPAD_WIDTH_RANGE.min),
                max: String(TRACKPAD_WIDTH_RANGE.max),
                step: String(WIDTH_STEP),
                "aria-label": "Trackpad width",
            },
        });
        this.widthInput.addEventListener("input", () => {
            const width = clampWidth(Number(this.widthInput.value));
            actions.change((panel) => ({ ...panel, trackpadWidth: width }));
        });
        this.widthField = h("label", { className: "editor-width" }, [h("span", { text: "Width" }), this.widthInput]);

        this.element = h("div", { className: "layout-editor", attrs: { hidden: "" } }, [
            h("div", { className: "editor-row" }, [
                this.title,
                h("button", { className: "editor-button", text: "Reset", attrs: { type: "button" }, onClick: () => actions.reset() }),
                h("button", { className: "editor-button primary", text: "Done", attrs: { type: "button" }, onClick: () => actions.done() }),
            ]),
            h("div", { className: "editor-row" }, [this.swapButton, this.stripButton, this.buttonsButton, this.widthField]),
            this.hint,
        ]);
    }

    // Shows the editor's controls for the arrangement on screen now.
    show(panel: PanelLayout, facing: Facing, mode: InputMode): void {
        this.title.textContent = `Layout, held ${FACING_NAMES[facing]}`;
        const both = mode === "both";
        this.swapButton.hidden = !both;
        this.widthField.hidden = !both;
        this.stripButton.textContent = STRIP_NAMES[panel.stripSide];
        this.buttonsButton.textContent = BUTTON_NAMES[panel.buttonsPlace];
        if (document.activeElement !== this.widthInput) {
            this.widthInput.value = String(panel.trackpadWidth);
        }
        this.hint.textContent = both
            ? "Drag the bar between the keyboard and trackpad to resize them. Upright and sideways keep their own layouts."
            : "Upright and sideways keep their own layouts.";
    }
}
