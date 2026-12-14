import { h } from "../../../shared/dom";
import { icon } from "../icons";
import { Carry, wheelUnits } from "../motion";
import { button, scroll, type InputEvent } from "../protocol";
import type { Settings } from "../settings";
import { pressable } from "./press";

// One wheel notch, as Windows counts it.
const NOTCH = 120;

/*
    A narrow strip beside the trackpad: drag along it to scroll with one finger, or hold the
    arrows to scroll a notch at a time. The button above it is the middle mouse button.
*/
export function createScrollStrip(settings: Settings, send: (...events: InputEvent[]) => void): HTMLElement {
    const carry = new Carry();
    let lastY: number | null = null;

    const arrow = (direction: 1 | -1): HTMLElement => {
        const element = h("button", { className: "strip-arrow", attrs: { "aria-label": direction > 0 ? "Scroll up" : "Scroll down" } }, [
            icon(direction > 0 ? "up" : "down"),
        ]);
        pressable(element, () => send(scroll(0, direction * NOTCH)), true);
        return element;
    };

    const track = h("div", { className: "strip-track", attrs: { role: "application", "aria-label": "Scroll strip" } });
    track.addEventListener("pointerdown", (event) => {
        track.setPointerCapture(event.pointerId);
        track.classList.add("touched");
        lastY = event.clientY;
        carry.reset();
    });
    track.addEventListener("pointermove", (event) => {
        if (lastY === null) {
            return;
        }
        const units = wheelUnits(0, event.clientY - lastY, settings.scrollSpeed, settings.naturalScrolling);
        lastY = event.clientY;
        const step = carry.take(0, units.dy);
        if (step.dy !== 0) {
            send(scroll(0, step.dy));
        }
    });
    const lift = (): void => {
        lastY = null;
        track.classList.remove("touched");
    };
    track.addEventListener("pointerup", lift);
    track.addEventListener("pointercancel", lift);

    const middle = h("button", { className: "strip-middle", attrs: { "aria-label": "Middle click" } }, [icon("mouse")]);
    let middleHeld = false;
    const releaseMiddle = (): void => {
        if (middleHeld) {
            middleHeld = false;
            middle.classList.remove("down");
            send(button("Middle", false));
        }
    };
    middle.addEventListener("pointerdown", (event) => {
        event.preventDefault();
        middle.setPointerCapture(event.pointerId);
        middleHeld = true;
        middle.classList.add("down");
        send(button("Middle", true));
    });
    middle.addEventListener("pointerup", releaseMiddle);
    middle.addEventListener("pointercancel", releaseMiddle);

    return h("div", { className: "scroll-strip" }, [middle, h("div", { className: "strip-body" }, [arrow(1), track, arrow(-1)])]);
}
