import { h } from "../../shared/dom";
import { applyCorners, CORNER_LABELS, CORNERS, parseCorners, type Corners } from "../../shared/corners";

// The PC app's look, kept in this window's storage. Nothing here reaches the phone.

const CORNERS_KEY = "remote-cursor.corners";

function loadCorners(): Corners {
    try {
        return parseCorners(localStorage.getItem(CORNERS_KEY));
    } catch {
        // Storage can be off; the default look still applies.
        return parseCorners(null);
    }
}

export class Appearance {
    private corners: Corners = loadCorners();

    constructor(private readonly root: HTMLElement) {
        applyCorners(this.corners, root);
    }

    private choose(corners: Corners): void {
        this.corners = corners;
        applyCorners(corners, this.root);
        try {
            localStorage.setItem(CORNERS_KEY, corners);
        } catch {
            // The choice still applies until the window closes.
        }
    }

    card(): HTMLElement {
        const buttons = CORNERS.map((option) =>
            h("button", {
                className: "segment",
                text: CORNER_LABELS[option],
                attrs: { type: "button", "aria-pressed": String(option === this.corners) },
                onClick: () => {
                    this.choose(option);
                    for (const [index, button] of buttons.entries()) {
                        button.setAttribute("aria-pressed", String(CORNERS[index] === option));
                    }
                },
            }),
        );
        return h("section", { className: "card" }, [
            h("h2", { text: "Look" }),
            h("p", { className: "muted", text: "Corners" }),
            h("div", { className: "segments", attrs: { role: "group", "aria-label": "Corners" } }, buttons),
        ]);
    }
}
