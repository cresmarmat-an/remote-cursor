// Time a button must be held before it starts repeating, and the gap between repeats.
export const REPEAT_DELAY_MS = 400;
export const REPEAT_INTERVAL_MS = 50;

/*
    Calls `onDown` when a finger touches the element and `onUp` when it lifts or the touch
    is taken away, like the two halves of a hardware key press. `.down` shows the pressed
    look, since `:active` lags on Android web views. A second finger on the same element
    is ignored until the first lifts.
*/
export function holdable(element: HTMLElement, onDown: () => void, onUp: () => void): void {
    let pointer: number | null = null;

    const lift = (event: PointerEvent): void => {
        if (event.pointerId !== pointer) {
            return;
        }
        pointer = null;
        element.classList.remove("down");
        onUp();
    };

    element.addEventListener("pointerdown", (event) => {
        // Keeps focus where it is, so the phone keyboard stays open while keys are tapped.
        event.preventDefault();
        if (pointer !== null) {
            return;
        }
        pointer = event.pointerId;
        element.setPointerCapture(event.pointerId);
        element.classList.add("down");
        onDown();
    });
    element.addEventListener("pointerup", lift);
    element.addEventListener("pointercancel", lift);
    element.addEventListener("lostpointercapture", lift);
    element.addEventListener("contextmenu", (event) => event.preventDefault());
}

/*
    Acts on touch down and repeats while held, for buttons that are not keys, such as
    scrolling. `onRelease` runs once the finger lifts.
*/
export function pressable(element: HTMLElement, onPress: () => void, onRelease: () => void): void {
    let delayTimer: number | undefined;
    let repeatTimer: number | undefined;
    holdable(
        element,
        () => {
            onPress();
            delayTimer = window.setTimeout(() => {
                repeatTimer = window.setInterval(onPress, REPEAT_INTERVAL_MS);
            }, REPEAT_DELAY_MS);
        },
        () => {
            window.clearTimeout(delayTimer);
            window.clearInterval(repeatTimer);
            onRelease();
        },
    );
}
