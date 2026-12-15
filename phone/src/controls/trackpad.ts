import { h } from "../../../shared/dom";
import { GestureRecognizer, type GestureAction } from "../gestures";
import type { PressFeedback } from "../haptics";
import { icon, type IconName } from "../../../shared/icons";
import { Carry, pointerGain, wheelUnits } from "../motion";
import { button, pointerMove, scroll, type InputEvent, type MouseButton } from "../protocol";
import type { Settings } from "../settings";
import { holdable } from "./press";

/*
    Puts the keyboard's held and latched modifiers down for a click or scroll, so Ctrl+click
    and Ctrl+scroll work. `finish` with the same id lets go of one-shot latches it used.
*/
export interface ModifierHooks {
    engage(id: string): InputEvent[];
    finish(id: string): InputEvent[];
}

export interface Trackpad {
    element: HTMLElement;
    // Lets go of anything held, for when the connection ends mid-gesture.
    reset(): void;
}

const CLICK_ID = "trackpad-click";
const DRAG_ID = "trackpad-drag";
const SCROLL_ID = "trackpad-scroll";

function trackpadHint(settings: Settings): string {
    const tap = settings.tapToClick ? " Tap to click, or tap then hold to drag." : "";
    const fingers = settings.multiTouch ? " Two fingers scroll." : "";
    return `Move with one finger.${tap}${fingers}`;
}

// The touch surface. Gestures become pointer, scroll and click input for the PC.
export function createTrackpad(
    settings: Settings,
    send: (...events: InputEvent[]) => void,
    modifiers: ModifierHooks,
): Trackpad {
    const current = settings;
    const recognizer = new GestureRecognizer({ tapToClick: settings.tapToClick, multiTouch: settings.multiTouch });
    const pointerCarry = new Carry();
    const scrollCarry = new Carry();

    const element = h("div", { className: "trackpad", attrs: { role: "application", "aria-label": "Trackpad" } }, [
        h("p", { className: "trackpad-hint", text: trackpadHint(settings) }),
    ]);

    function perform(actions: readonly GestureAction[]): void {
        for (const action of actions) {
            switch (action.kind) {
                case "move": {
                    const distance = Math.hypot(action.dx, action.dy);
                    const gain = pointerGain(distance / action.elapsed, current.pointerSpeed);
                    const step = pointerCarry.take(action.dx * gain, action.dy * gain);
                    if (step.dx !== 0 || step.dy !== 0) {
                        send(pointerMove(step.dx, step.dy));
                    }
                    break;
                }
                case "scroll": {
                    const units = wheelUnits(action.dx, action.dy, current.scrollSpeed, current.naturalScrolling);
                    const step = scrollCarry.take(units.dx, units.dy);
                    if (step.dx !== 0 || step.dy !== 0) {
                        send(...modifiers.engage(SCROLL_ID), scroll(step.dx, step.dy));
                    }
                    break;
                }
                case "click":
                    send(
                        ...modifiers.engage(CLICK_ID),
                        button(action.button, true),
                        button(action.button, false),
                        ...modifiers.finish(CLICK_ID),
                    );
                    break;
                case "press":
                    send(...modifiers.engage(DRAG_ID), button(action.button, true));
                    break;
                case "release":
                    send(button(action.button, false), ...modifiers.finish(DRAG_ID));
                    break;
            }
        }
    }

    // Fingers on the pad now; the lit edge shows only while at least one is down.
    const fingers = new Set<number>();
    const setTouched = (): void => {
        element.classList.toggle("touched", fingers.size > 0);
    };

    element.addEventListener("pointerdown", (event) => {
        element.setPointerCapture(event.pointerId);
        fingers.add(event.pointerId);
        setTouched();
        perform(recognizer.down(event.pointerId, event.clientX, event.clientY, event.timeStamp));
    });
    element.addEventListener("pointermove", (event) => {
        perform(recognizer.move(event.pointerId, event.clientX, event.clientY, event.timeStamp));
    });
    // A scroll ends when the fingers lift; one-shot modifiers last for the whole scroll.
    const endScroll = (): void => {
        const events = modifiers.finish(SCROLL_ID);
        if (events.length > 0) {
            send(...events);
        }
    };
    const lift = (event: PointerEvent): void => {
        perform(recognizer.up(event.pointerId, event.timeStamp));
        endScroll();
        fingers.delete(event.pointerId);
        setTouched();
    };
    element.addEventListener("pointerup", lift);
    element.addEventListener("pointercancel", () => {
        perform(recognizer.cancel());
        endScroll();
        fingers.clear();
        setTouched();
    });
    // A long press would otherwise open the web view's own menu.
    element.addEventListener("contextmenu", (event) => event.preventDefault());

    return {
        element,
        reset: () => {
            recognizer.cancel();
            fingers.clear();
            setTouched();
            pointerCarry.reset();
            scrollCarry.reset();
        },
    };
}

const BUTTON_LABELS: Record<MouseButton, string> = {
    Left: "Left click",
    Middle: "Middle click",
    Right: "Right click",
};

const BUTTON_ICONS: Record<MouseButton, IconName> = {
    Left: "mouseLeft",
    Middle: "mouseMiddle",
    Right: "mouseRight",
};

/*
    Left, middle and right buttons that stay pressed while held, for drags and precise
    clicks. Left and right share the width equally, so the middle button sits exactly
    between them.
*/
export function createMouseButtons(
    send: (...events: InputEvent[]) => void,
    modifiers: ModifierHooks,
    feedback: PressFeedback,
): HTMLElement {
    const make = (which: MouseButton): HTMLElement => {
        const label = BUTTON_LABELS[which];
        const id = `mouse-${which}`;
        const element = h("button", { className: `mouse-button ${which.toLowerCase()}`, attrs: { "aria-label": label, title: label } }, [
            icon(BUTTON_ICONS[which]),
        ]);
        holdable(
            element,
            () => {
                feedback();
                send(...modifiers.engage(id), button(which, true));
            },
            () => {
                send(button(which, false), ...modifiers.finish(id));
            },
        );
        return element;
    };
    return h("div", { className: "mouse-buttons" }, [make("Left"), make("Middle"), make("Right")]);
}
