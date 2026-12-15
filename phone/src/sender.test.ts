import { describe, expect, it } from "vitest";
import { button, keyState, pointerMove, scroll, MAX_POINTER_DELTA, RELEASE_ALL, type InputEvent } from "./protocol";
import { appendMerged, InputSender } from "./sender";

describe("appendMerged", () => {
    it("adds up moves and scrolls but keeps clicks in place", () => {
        const queue: InputEvent[] = [];
        appendMerged(queue, pointerMove(1, 2));
        appendMerged(queue, pointerMove(3, -1));
        appendMerged(queue, button("Left", true));
        appendMerged(queue, pointerMove(5, 5));
        appendMerged(queue, scroll(0, 10));
        appendMerged(queue, scroll(0, 20));
        expect(queue).toEqual([pointerMove(4, 1), button("Left", true), pointerMove(5, 5), scroll(0, 30)]);
    });

    it("starts a new move rather than going over the limit", () => {
        const queue: InputEvent[] = [];
        appendMerged(queue, pointerMove(MAX_POINTER_DELTA, 0));
        appendMerged(queue, pointerMove(1, 0));
        expect(queue).toEqual([pointerMove(MAX_POINTER_DELTA, 0), pointerMove(1, 0)]);
    });

    it("never merges release all", () => {
        const queue: InputEvent[] = [];
        appendMerged(queue, RELEASE_ALL);
        appendMerged(queue, RELEASE_ALL);
        appendMerged(queue, pointerMove(1, 0));
        expect(queue).toEqual([RELEASE_ALL, RELEASE_ALL, pointerMove(1, 0)]);
    });
});

describe("InputSender", () => {
    it("sends once per frame and waits for the previous batch", async () => {
        const frames: Array<() => void> = [];
        const sent: InputEvent[][] = [];
        let accept: () => void = () => undefined;
        const sender = new InputSender(
            (events) => {
                sent.push(events);
                return new Promise<void>((resolve) => {
                    accept = resolve;
                });
            },
            (run) => frames.push(run),
            () => undefined,
        );
        sender.push(pointerMove(1, 1));
        sender.push(pointerMove(1, 1));
        expect(frames).toHaveLength(1);
        frames.shift()?.();
        expect(sent).toEqual([[pointerMove(2, 2)]]);

        sender.push(button("Left", true));
        // Nothing is scheduled while the first batch is on its way.
        expect(frames).toHaveLength(0);
        accept();
        await Promise.resolve();
        await Promise.resolve();
        expect(frames).toHaveLength(1);
        frames.shift()?.();
        expect(sent[1]).toEqual([button("Left", true)]);
    });

    it("sends urgent input without waiting for a frame, after what was queued", async () => {
        const frames: Array<() => void> = [];
        const sent: InputEvent[][] = [];
        let accept: () => void = () => undefined;
        const sender = new InputSender(
            (events) => {
                sent.push(events);
                return new Promise<void>((resolve) => {
                    accept = resolve;
                });
            },
            (run) => frames.push(run),
            () => undefined,
        );
        sender.push(keyState("Space", true));
        frames.shift()?.();
        sender.pushNow(RELEASE_ALL);
        expect(sent).toEqual([[keyState("Space", true)]]);
        accept();
        await Promise.resolve();
        await Promise.resolve();
        expect(sent).toEqual([[keyState("Space", true)], [RELEASE_ALL]]);
        expect(frames).toHaveLength(0);
    });

    it("reports failures and keeps going", async () => {
        const errors: unknown[] = [];
        const frames: Array<() => void> = [];
        const sender = new InputSender(
            () => Promise.reject(new Error("not connected")),
            (run) => frames.push(run),
            (error) => errors.push(error),
        );
        sender.push(pointerMove(1, 0));
        frames.shift()?.();
        await Promise.resolve();
        await Promise.resolve();
        expect(errors).toHaveLength(1);
        sender.push(pointerMove(1, 0));
        expect(frames).toHaveLength(1);
    });
});
