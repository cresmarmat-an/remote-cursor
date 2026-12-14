/*
    Reads trackpad gestures from raw touch points. Pure logic: the screen feeds it touch
    downs, moves and ups with timestamps, and it answers with what the user meant.

    - One finger moves the pointer. A quick tap clicks.
    - Two fingers scroll. A quick two-finger tap right-clicks; three fingers middle-click.
    - Tap, then touch again and move, drags with the left button held.
    - With multi-touch off, only the first finger counts, so a resting second finger
      neither scrolls nor right-clicks.
*/

import type { MouseButton } from "./protocol";

// Finger travel, in CSS pixels, that still counts as a tap.
export const TAP_SLOP = 10;
// Longest touch, in milliseconds, that still counts as a tap.
export const TAP_TIME = 220;
// Time after a tap, in milliseconds, in which touching again starts a drag.
export const DOUBLE_TAP_TIME = 280;

export type GestureAction =
    | { kind: "move"; dx: number; dy: number; elapsed: number }
    | { kind: "scroll"; dx: number; dy: number }
    | { kind: "click"; button: MouseButton }
    | { kind: "press"; button: MouseButton }
    | { kind: "release"; button: MouseButton };

interface TouchPoint {
    startX: number;
    startY: number;
    x: number;
    y: number;
    time: number;
}

type Mode = "undecided" | "pointer" | "scroll" | "none";

const TAP_BUTTONS: readonly MouseButton[] = ["Left", "Right", "Middle"];

export interface GestureOptions {
    tapToClick: boolean;
    multiTouch: boolean;
}

export class GestureRecognizer {
    private readonly touches = new Map<number, TouchPoint>();
    private mode: Mode = "undecided";
    private mostFingers = 0;
    private startTime = 0;
    private moved = false;
    private dragArmed = false;
    private dragging = false;
    private lastTapEnd = Number.NEGATIVE_INFINITY;

    constructor(private readonly options: GestureOptions) {}

    down(id: number, x: number, y: number, time: number): GestureAction[] {
        if (!this.options.multiTouch && this.touches.size > 0) {
            // Ignored for good: its moves and lift find no touch and do nothing.
            return [];
        }
        if (this.touches.size === 0) {
            this.mode = "undecided";
            this.mostFingers = 0;
            this.startTime = time;
            this.moved = false;
            this.dragArmed = this.options.tapToClick && time - this.lastTapEnd <= DOUBLE_TAP_TIME;
        }
        this.touches.set(id, { startX: x, startY: y, x, y, time });
        this.mostFingers = Math.max(this.mostFingers, this.touches.size);
        if (this.touches.size > 1) {
            // A second finger means this is not the start of a drag.
            this.dragArmed = false;
        }
        return [];
    }

    move(id: number, x: number, y: number, time: number): GestureAction[] {
        const touch = this.touches.get(id);
        if (touch === undefined) {
            return [];
        }
        const dx = x - touch.x;
        const dy = y - touch.y;
        const elapsed = Math.max(time - touch.time, 1);
        touch.x = x;
        touch.y = y;
        touch.time = time;

        if (!this.moved) {
            if (Math.hypot(x - touch.startX, y - touch.startY) < TAP_SLOP) {
                return [];
            }
            this.moved = true;
            this.mode = this.mostFingers === 1 ? "pointer" : this.mostFingers === 2 ? "scroll" : "none";
            // Count the travel inside the slop too, so the pointer does not lag the finger.
            return this.start(x - touch.startX, y - touch.startY, elapsed);
        }
        return this.continue(dx, dy, elapsed);
    }

    up(id: number, time: number): GestureAction[] {
        if (!this.touches.delete(id) || this.touches.size > 0) {
            return [];
        }
        const actions: GestureAction[] = [];
        if (this.dragging) {
            actions.push({ kind: "release", button: "Left" });
            this.dragging = false;
        } else if (this.options.tapToClick && !this.moved && time - this.startTime <= TAP_TIME) {
            const tapButton = TAP_BUTTONS[this.mostFingers - 1];
            if (tapButton !== undefined) {
                actions.push({ kind: "click", button: tapButton });
            }
            this.lastTapEnd = this.mostFingers === 1 ? time : Number.NEGATIVE_INFINITY;
        }
        this.dragArmed = false;
        return actions;
    }

    // The screen lost the touches (say, a system gesture took over). Lets go of any drag.
    cancel(): GestureAction[] {
        this.touches.clear();
        this.dragArmed = false;
        this.lastTapEnd = Number.NEGATIVE_INFINITY;
        if (!this.dragging) {
            return [];
        }
        this.dragging = false;
        return [{ kind: "release", button: "Left" }];
    }

    private start(dx: number, dy: number, elapsed: number): GestureAction[] {
        if (this.mode === "pointer" && this.dragArmed) {
            this.dragging = true;
            return [{ kind: "press", button: "Left" }, ...this.continue(dx, dy, elapsed)];
        }
        return this.continue(dx, dy, elapsed);
    }

    private continue(dx: number, dy: number, elapsed: number): GestureAction[] {
        switch (this.mode) {
            case "pointer":
                return [{ kind: "move", dx, dy, elapsed }];
            case "scroll": {
                // Each of the two fingers reports its own move; half of each is their average.
                const share = 1 / Math.max(this.touches.size, 1);
                return [{ kind: "scroll", dx: dx * share, dy: dy * share }];
            }
            case "undecided":
            case "none":
                return [];
        }
    }
}
