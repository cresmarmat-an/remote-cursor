import { h } from "../../../shared/dom";
import { icon } from "../../../shared/icons";
import { Carry, wheelUnits } from "../motion";
import { scroll, type InputEvent } from "../protocol";
import type { Settings } from "../settings";
import { pressable } from "./press";
import type { ModifierHooks } from "./trackpad";

// One wheel notch, as Windows counts it.
const NOTCH = 120;
const STRIP_ID = "scroll-strip";

/*
    A narrow strip beside the trackpad: drag along it to scroll with one finger, or hold the
    arrows to scroll a notch at a time. Held modifiers apply, so Ctrl+scroll zooms.
*/
export function createScrollStrip(
    settings: Settings,
    send: (...events: InputEvent[]) => void,
    modifiers: ModifierHooks,
): HTMLElement {
    const carry = new Carry();
    let lastY: number | null = null;

    // One scroll step; one-shot modifiers stay down until the finger lifts.
    const scrollBy = (dy: number): void => send(...modifiers.engage(STRIP_ID), scroll(0, dy));
    const endScroll = (): void => {
        const events = modifiers.finish(STRIP_ID);
        if (events.length > 0) {
            send(...events);
        }
    };

    const arrow = (direction: 1 | -1): HTMLElement => {
        const element = h("button", { className: "strip-arrow", attrs: { "aria-label": direction > 0 ? "Scroll up" : "Scroll down" } }, [
            icon(direction > 0 ? "up" : "down"),
        ]);
        pressable(element, () => scrollBy(direction * NOTCH), endScroll);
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
            scrollBy(step.dy);
        }
    });
    const lift = (): void => {
        if (lastY === null) {
            return;
        }
        lastY = null;
        track.classList.remove("touched");
        endScroll();
    };
    track.addEventListener("pointerup", lift);
    track.addEventListener("pointercancel", lift);
    track.addEventListener("lostpointercapture", lift);

    return h("div", { className: "scroll-strip" }, [arrow(1), track, arrow(-1)]);
}
