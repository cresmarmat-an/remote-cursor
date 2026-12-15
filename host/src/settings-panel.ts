import { h } from "../../shared/dom";
import { applyCorners, CORNER_LABELS, CORNERS, parseCorners, type Corners } from "../../shared/corners";
import { icon } from "../../shared/icons";
import type { UpdateNotice } from "./updates";

/*
    The PC app's Settings, opened from the title bar and shown as a panel over the window.
    Choices are kept in this window's storage; nothing here reaches the phone.
*/

const CORNERS_KEY = "remote-cursor.corners";

function loadCorners(): Corners {
    try {
        return parseCorners(localStorage.getItem(CORNERS_KEY));
    } catch {
        // Storage can be off; the default look still applies.
        return parseCorners(null);
    }
}

function saveCorners(corners: Corners): void {
    try {
        localStorage.setItem(CORNERS_KEY, corners);
    } catch {
        // The choice still applies until the window closes.
    }
}

export class SettingsPanel {
    readonly element: HTMLDialogElement;
    private readonly updateLine: HTMLParagraphElement;
    private readonly checkButton: HTMLButtonElement;

    constructor(
        private readonly root: HTMLElement,
        private readonly updates: UpdateNotice,
    ) {
        const corners = loadCorners();
        applyCorners(corners, root);
        this.updateLine = h("p", { className: "muted", attrs: { role: "status" } });
        this.checkButton = h("button", { text: "Check for updates", onClick: () => void this.updates.checkNow() });
        this.element = h("dialog", { className: "settings-panel", attrs: { "aria-labelledby": "settings-title" } }, [
            h("header", { className: "panel-bar" }, [
                h("h2", { className: "grow", text: "Settings", attrs: { id: "settings-title" } }),
                h("button", { className: "icon-button", attrs: { "aria-label": "Close settings" }, onClick: () => this.close() }, [
                    icon("close"),
                ]),
            ]),
            h("div", { className: "panel-body" }, [
                h("section", { className: "panel-section" }, [
                    h("h3", { text: "Look" }),
                    this.cornersChoice(corners),
                ]),
                h("section", { className: "panel-section" }, [
                    h("h3", { text: "Updates" }),
                    h("p", { text: `Remote Cursor ${__APP_VERSION__}` }),
                    this.updateLine,
                    h("div", { className: "row" }, [this.checkButton]),
                ]),
            ]),
        ]);
        // A click on the dimmed area around the panel closes it, like Esc does.
        this.element.addEventListener("click", (event) => {
            if (event.target === this.element) {
                this.close();
            }
        });
        this.refresh();
    }

    open(): void {
        if (!this.element.open) {
            this.refresh();
            this.element.showModal();
        }
    }

    close(): void {
        this.element.close();
    }

    // Called when the update status changes.
    refresh(): void {
        this.updateLine.textContent = this.updates.summary();
        this.checkButton.disabled = this.updates.busy;
    }

    private cornersChoice(current: Corners): HTMLElement {
        const buttons = CORNERS.map((option) =>
            h("button", {
                className: "segment",
                text: CORNER_LABELS[option],
                attrs: { type: "button", "aria-pressed": String(option === current) },
                onClick: () => {
                    applyCorners(option, this.root);
                    saveCorners(option);
                    for (const [index, button] of buttons.entries()) {
                        button.setAttribute("aria-pressed", String(CORNERS[index] === option));
                    }
                },
            }),
        );
        return h("div", { className: "field" }, [
            h("span", { text: "Corners" }),
            h("div", { className: "segments", attrs: { role: "group", "aria-label": "Corners" } }, buttons),
        ]);
    }
}
