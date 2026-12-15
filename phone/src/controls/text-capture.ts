import { h } from "../../../shared/dom";
import type { InputEvent } from "../protocol";
import { applyModifiers, changeToEvents, diffText } from "../typing";

/*
    One character always sits in the hidden field, so pressing Backspace on the phone
    keyboard has something to delete and shows up as a change.
*/
const SENTINEL = " ";
// The field is reset to the sentinel once it grows past this, when no word is being composed.
const RESET_LENGTH = 32;

export interface TextCapture {
    element: HTMLTextAreaElement;
    open(): void;
    close(): void;
    isOpen(): boolean;
}

/*
    A hidden text field that brings up the phone's own keyboard. Whatever the keyboard does
    to the field is sent to the PC as key presses and text.
*/
export function createTextCapture(
    send: (...events: InputEvent[]) => void,
    // Bits for the first character typed, and anything to send after it.
    takeModifiers: () => { bits: number; after: InputEvent[] },
    onOpenChange: (open: boolean) => void,
): TextCapture {
    const element = h("textarea", {
        className: "text-capture",
        attrs: {
            autocapitalize: "off",
            autocomplete: "off",
            spellcheck: "false",
            "aria-label": "Type on the PC",
            rows: "1",
        },
    });
    let previous = SENTINEL;
    let composing = false;

    function reset(): void {
        element.value = SENTINEL;
        previous = SENTINEL;
        element.setSelectionRange(SENTINEL.length, SENTINEL.length);
    }

    element.addEventListener("compositionstart", () => {
        composing = true;
    });
    element.addEventListener("compositionend", () => {
        composing = false;
        if (element.value.length > RESET_LENGTH) {
            reset();
        }
    });
    element.addEventListener("input", () => {
        const current = element.value;
        const events = changeToEvents(diffText(previous, current));
        previous = current;
        if (events.length > 0) {
            const { bits, after } = takeModifiers();
            send(...applyModifiers(events, bits), ...after);
        }
        if (!composing && (current.length === 0 || current.length > RESET_LENGTH || current.includes("\n"))) {
            reset();
        }
    });
    element.addEventListener("focus", () => onOpenChange(true));
    element.addEventListener("blur", () => onOpenChange(false));
    reset();

    return {
        element,
        open: () => {
            reset();
            element.focus();
        },
        close: () => element.blur(),
        isOpen: () => document.activeElement === element,
    };
}
