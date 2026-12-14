// Time a key must be held before it starts repeating, and the gap between repeats.
export const REPEAT_DELAY_MS = 400;
export const REPEAT_INTERVAL_MS = 50;

/*
    Makes a key act on touch down rather than on release, which feels instant, and repeat
    while held, like a hardware key. `.down` shows the pressed look, since `:active` lags
    on Android web views.
*/
export function pressable(element: HTMLElement, onPress: () => void, repeats: boolean): void {
    let delayTimer: number | undefined;
    let repeatTimer: number | undefined;

    const stop = (): void => {
        window.clearTimeout(delayTimer);
        window.clearInterval(repeatTimer);
        delayTimer = undefined;
        repeatTimer = undefined;
        element.classList.remove("down");
    };

    element.addEventListener("pointerdown", (event) => {
        // Keeps focus where it is, so the phone keyboard stays open while keys are tapped.
        event.preventDefault();
        element.setPointerCapture(event.pointerId);
        stop();
        element.classList.add("down");
        onPress();
        if (repeats) {
            delayTimer = window.setTimeout(() => {
                repeatTimer = window.setInterval(onPress, REPEAT_INTERVAL_MS);
            }, REPEAT_DELAY_MS);
        }
    });
    element.addEventListener("pointerup", stop);
    element.addEventListener("pointercancel", stop);
    element.addEventListener("contextmenu", (event) => event.preventDefault());
}
