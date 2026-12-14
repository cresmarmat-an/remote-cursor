/*
    Sends input to the PC once per screen frame. Pointer moves and scrolls that arrive in
    the same frame are added together, everything else keeps its order, and a batch only
    goes out after the previous one was accepted, so nothing can overtake anything else.
*/

import { MAX_EVENTS_PER_CALL, MAX_POINTER_DELTA, MAX_SCROLL_DELTA, type InputEvent } from "./protocol";

export type SendBatch = (events: InputEvent[]) => Promise<void>;
export type ScheduleFrame = (run: () => void) => void;

export class InputSender {
    private queue: InputEvent[] = [];
    private scheduled = false;
    private sending = false;

    constructor(
        private readonly sendBatch: SendBatch,
        private readonly scheduleFrame: ScheduleFrame,
        private readonly onError: (error: unknown) => void,
    ) {}

    push(...events: InputEvent[]): void {
        for (const event of events) {
            appendMerged(this.queue, event);
        }
        this.schedule();
    }

    // Forgets input that has not gone out yet, for when the connection ends.
    clear(): void {
        this.queue = [];
    }

    private schedule(): void {
        if (this.scheduled || this.sending || this.queue.length === 0) {
            return;
        }
        this.scheduled = true;
        this.scheduleFrame(() => {
            this.scheduled = false;
            void this.flush();
        });
    }

    private async flush(): Promise<void> {
        const batch = this.queue.splice(0, MAX_EVENTS_PER_CALL);
        if (batch.length === 0) {
            return;
        }
        this.sending = true;
        try {
            await this.sendBatch(batch);
        } catch (error: unknown) {
            this.onError(error);
        } finally {
            this.sending = false;
            this.schedule();
        }
    }
}

// Adds `event` to the end of `queue`, folding it into a pointer move or scroll there.
export function appendMerged(queue: InputEvent[], event: InputEvent): void {
    const last = queue[queue.length - 1];
    if (last !== undefined && "PointerMove" in last && "PointerMove" in event) {
        const dx = last.PointerMove.dx + event.PointerMove.dx;
        const dy = last.PointerMove.dy + event.PointerMove.dy;
        if (Math.abs(dx) <= MAX_POINTER_DELTA && Math.abs(dy) <= MAX_POINTER_DELTA) {
            queue[queue.length - 1] = { PointerMove: { dx, dy } };
            return;
        }
    }
    if (last !== undefined && "Scroll" in last && "Scroll" in event) {
        const dx = last.Scroll.dx + event.Scroll.dx;
        const dy = last.Scroll.dy + event.Scroll.dy;
        if (Math.abs(dx) <= MAX_SCROLL_DELTA && Math.abs(dy) <= MAX_SCROLL_DELTA) {
            queue[queue.length - 1] = { Scroll: { dx, dy } };
            return;
        }
    }
    queue.push(event);
}
