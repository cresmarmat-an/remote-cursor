import { describe, expect, it } from "vitest";
import { CORNERS, DEFAULT_CORNERS, cornerScale, parseCorners } from "./corners";

describe("parseCorners", () => {
    it("keeps every known choice", () => {
        for (const corners of CORNERS) {
            expect(parseCorners(corners)).toBe(corners);
        }
    });

    it("falls back to the default for anything else", () => {
        for (const value of [null, undefined, "", "ROUND", 1, {}, ["round"]]) {
            expect(parseCorners(value)).toBe(DEFAULT_CORNERS);
        }
    });
});

describe("cornerScale", () => {
    it("grows from square to round", () => {
        const scales = CORNERS.map(cornerScale);
        expect(scales[0]).toBe(0);
        expect(scales[scales.length - 1]).toBe(1);
        for (let index = 1; index < scales.length; index += 1) {
            expect(scales[index]).toBeGreaterThan(scales[index - 1] ?? Infinity);
        }
    });

    it("makes the default less round than before", () => {
        expect(cornerScale(DEFAULT_CORNERS)).toBeLessThan(1);
    });
});
