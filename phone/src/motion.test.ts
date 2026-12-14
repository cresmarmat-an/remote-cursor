import { describe, expect, it } from "vitest";
import { Carry, pointerGain, wheelUnits } from "./motion";

describe("pointerGain", () => {
    it("does not accelerate slow movement", () => {
        expect(pointerGain(0, 1.5)).toBe(1.5);
        expect(pointerGain(0.1, 1.5)).toBe(1.5);
    });

    it("grows with speed up to a cap", () => {
        expect(pointerGain(1.1, 1)).toBeCloseTo(2.2);
        expect(pointerGain(50, 1)).toBeCloseTo(pointerGain(2.1, 1));
        expect(pointerGain(50, 1)).toBeCloseTo(3.4);
    });

    it("treats bad speeds as no movement", () => {
        expect(pointerGain(Number.NaN, 2)).toBe(2);
        expect(pointerGain(-5, 2)).toBe(2);
    });
});

describe("wheelUnits", () => {
    it("follows the finger with natural scrolling", () => {
        // Finger moves up: the page should move up, which is a wheel turned down.
        expect(wheelUnits(0, -10, 1, true)).toEqual({ dx: 0, dy: -40 });
        expect(wheelUnits(-10, 0, 1, true)).toEqual({ dx: 40, dy: 0 });
    });

    it("works like a mouse wheel without natural scrolling", () => {
        expect(wheelUnits(0, -10, 1, false)).toEqual({ dx: 0, dy: 40 });
        expect(wheelUnits(0, -10, 2, false)).toEqual({ dx: 0, dy: 80 });
    });
});

describe("Carry", () => {
    it("keeps fractions until they add up", () => {
        const carry = new Carry();
        expect(carry.take(0.4, -0.4)).toEqual({ dx: 0, dy: 0 });
        expect(carry.take(0.4, -0.4)).toEqual({ dx: 0, dy: 0 });
        expect(carry.take(0.4, -0.4)).toEqual({ dx: 1, dy: -1 });
        carry.reset();
        expect(carry.take(0.5, 0.5)).toEqual({ dx: 0, dy: 0 });
    });
});
