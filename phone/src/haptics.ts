// How long one buzz lasts: enough to feel a key go down without slowing fast typing.
const TICK_MS = 8;

/*
    A short buzz for a key or button going down. Phones without a motor, or a web view
    that refuses, simply stay silent.
*/
export function buzz(): void {
    if (typeof navigator.vibrate === "function") {
        navigator.vibrate(TICK_MS);
    }
}

// What a control calls when something goes down, so the vibrate setting lives in one place.
export type PressFeedback = () => void;

export function pressFeedback(vibrate: boolean): PressFeedback {
    return vibrate ? buzz : () => undefined;
}
