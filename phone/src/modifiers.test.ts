import { describe, expect, it } from "vitest";
import { StickyModifiers } from "./modifiers";
import { ALT, CTRL, SHIFT } from "./protocol";

describe("StickyModifiers", () => {
    it("cycles off, once, locked, off", () => {
        const modifiers = new StickyModifiers();
        expect(modifiers.tap("ctrl")).toBe("once");
        expect(modifiers.tap("ctrl")).toBe("locked");
        expect(modifiers.tap("ctrl")).toBe("off");
    });

    it("drops one-shot modifiers after a key but keeps locked ones", () => {
        const modifiers = new StickyModifiers();
        modifiers.tap("ctrl");
        modifiers.tap("shift");
        modifiers.tap("shift");
        modifiers.tap("alt");
        expect(modifiers.consume()).toBe(CTRL | SHIFT | ALT);
        expect(modifiers.consume()).toBe(SHIFT);
        expect(modifiers.mode("ctrl")).toBe("off");
        modifiers.clear();
        expect(modifiers.bits()).toBe(0);
    });
});
