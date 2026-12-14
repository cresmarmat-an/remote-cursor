import { describe, expect, it } from "vitest";
import { DOUBLE_TAP_TIME, GestureRecognizer, TAP_TIME, type GestureAction } from "./gestures";

function kinds(actions: GestureAction[]): string[] {
    return actions.map((action) => ("button" in action ? `${action.kind}:${action.button}` : action.kind));
}

describe("GestureRecognizer", () => {
    it("clicks on a quick tap", () => {
        const pad = new GestureRecognizer({ tapToClick: true, multiTouch: true });
        pad.down(1, 50, 50, 0);
        pad.move(1, 53, 52, 40);
        expect(kinds(pad.up(1, 100))).toEqual(["click:Left"]);
    });

    it("does not click on a slow touch or when taps are off", () => {
        const pad = new GestureRecognizer({ tapToClick: true, multiTouch: true });
        pad.down(1, 50, 50, 0);
        expect(pad.up(1, TAP_TIME + 1)).toEqual([]);

        const noTaps = new GestureRecognizer({ tapToClick: false, multiTouch: true });
        noTaps.down(1, 50, 50, 0);
        expect(noTaps.up(1, 50)).toEqual([]);
    });

    it("moves the pointer without losing the travel inside the slop", () => {
        const pad = new GestureRecognizer({ tapToClick: true, multiTouch: true });
        pad.down(1, 0, 0, 0);
        expect(pad.move(1, 6, 0, 10)).toEqual([]);
        expect(pad.move(1, 12, 0, 20)).toEqual([{ kind: "move", dx: 12, dy: 0, elapsed: 10 }]);
        expect(pad.move(1, 15, 4, 30)).toEqual([{ kind: "move", dx: 3, dy: 4, elapsed: 10 }]);
        expect(pad.up(1, 400)).toEqual([]);
    });

    it("right-clicks on a two-finger tap and middle-clicks on three", () => {
        const two = new GestureRecognizer({ tapToClick: true, multiTouch: true });
        two.down(1, 10, 10, 0);
        two.down(2, 60, 10, 20);
        expect(two.up(1, 90)).toEqual([]);
        expect(kinds(two.up(2, 100))).toEqual(["click:Right"]);

        const three = new GestureRecognizer({ tapToClick: true, multiTouch: true });
        three.down(1, 10, 10, 0);
        three.down(2, 40, 10, 5);
        three.down(3, 70, 10, 10);
        three.up(1, 80);
        three.up(2, 85);
        expect(kinds(three.up(3, 90))).toEqual(["click:Middle"]);
    });

    it("scrolls with two fingers by their average movement", () => {
        const pad = new GestureRecognizer({ tapToClick: true, multiTouch: true });
        pad.down(1, 10, 100, 0);
        pad.down(2, 60, 100, 0);
        expect(pad.move(1, 10, 80, 20)).toEqual([{ kind: "scroll", dx: 0, dy: -10 }]);
        expect(pad.move(2, 60, 80, 20)).toEqual([{ kind: "scroll", dx: 0, dy: -10 }]);
        pad.up(1, 300);
        // The finger left behind does not start moving the pointer.
        expect(pad.move(2, 60, 40, 320)).toEqual([{ kind: "scroll", dx: 0, dy: -40 }]);
        expect(pad.up(2, 400)).toEqual([]);
    });

    it("drags after a tap and touch again", () => {
        const pad = new GestureRecognizer({ tapToClick: true, multiTouch: true });
        pad.down(1, 50, 50, 0);
        expect(kinds(pad.up(1, 80))).toEqual(["click:Left"]);
        pad.down(1, 50, 50, 80 + DOUBLE_TAP_TIME - 10);
        expect(kinds(pad.move(1, 70, 50, 400))).toEqual(["press:Left", "move"]);
        expect(kinds(pad.move(1, 80, 50, 420))).toEqual(["move"]);
        expect(kinds(pad.up(1, 900))).toEqual(["release:Left"]);
    });

    it("double-clicks on two quick taps", () => {
        const pad = new GestureRecognizer({ tapToClick: true, multiTouch: true });
        pad.down(1, 50, 50, 0);
        expect(kinds(pad.up(1, 60))).toEqual(["click:Left"]);
        pad.down(1, 50, 50, 150);
        expect(kinds(pad.up(1, 210))).toEqual(["click:Left"]);
    });

    it("does not start a drag when the second touch comes late", () => {
        const pad = new GestureRecognizer({ tapToClick: true, multiTouch: true });
        pad.down(1, 50, 50, 0);
        pad.up(1, 60);
        pad.down(1, 50, 50, 60 + DOUBLE_TAP_TIME + 1);
        expect(kinds(pad.move(1, 80, 50, 500))).toEqual(["move"]);
    });

    it("lets go of a drag when the touches are lost", () => {
        const pad = new GestureRecognizer({ tapToClick: true, multiTouch: true });
        pad.down(1, 50, 50, 0);
        pad.up(1, 60);
        pad.down(1, 50, 50, 100);
        pad.move(1, 80, 50, 150);
        expect(kinds(pad.cancel())).toEqual(["release:Left"]);
        expect(pad.cancel()).toEqual([]);
    });

    it("ignores touches it never saw start", () => {
        const pad = new GestureRecognizer({ tapToClick: true, multiTouch: true });
        expect(pad.move(9, 1, 1, 0)).toEqual([]);
        expect(pad.up(9, 0)).toEqual([]);
    });

    describe("with multi-touch off", () => {
        const singleFinger = (): GestureRecognizer => new GestureRecognizer({ tapToClick: true, multiTouch: false });

        it("moves the pointer with the first finger and ignores a second", () => {
            const pad = singleFinger();
            pad.down(1, 50, 50, 0);
            pad.down(2, 90, 50, 5);
            expect(kinds(pad.move(1, 80, 50, 40))).toEqual(["move"]);
            expect(pad.move(2, 140, 50, 40)).toEqual([]);
            expect(pad.up(2, 60)).toEqual([]);
            expect(kinds(pad.move(1, 100, 50, 80))).toEqual(["move"]);
            expect(pad.up(1, 100)).toEqual([]);
        });

        it("turns a two-finger tap into a left click, never a right click", () => {
            const pad = singleFinger();
            pad.down(1, 50, 50, 0);
            pad.down(2, 90, 50, 5);
            expect(pad.up(2, 40)).toEqual([]);
            expect(kinds(pad.up(1, 60))).toEqual(["click:Left"]);
        });

        it("does not scroll when two fingers move together", () => {
            const pad = singleFinger();
            pad.down(1, 50, 50, 0);
            pad.down(2, 90, 50, 0);
            expect(kinds(pad.move(1, 50, 90, 30))).toEqual(["move"]);
            expect(pad.move(2, 90, 90, 30)).toEqual([]);
        });

        it("starts fresh once every finger is up", () => {
            const pad = singleFinger();
            pad.down(1, 50, 50, 0);
            pad.down(2, 90, 50, 5);
            pad.up(1, 300);
            pad.up(2, 310);
            pad.down(3, 50, 50, 1000);
            expect(kinds(pad.up(3, 1050))).toEqual(["click:Left"]);
        });
    });
});
