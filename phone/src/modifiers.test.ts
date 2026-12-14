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

describe("Fn and release", () => {
    it("tracks Fn without adding a bit for the PC", () => {
        const modifiers = new StickyModifiers();
        modifiers.tap("fn");
        modifiers.tap("ctrl");
        expect(modifiers.mode("fn")).toBe("once");
        expect(modifiers.consume()).toBe(CTRL);
        expect(modifiers.mode("fn")).toBe("off");
    });

    it("releases one modifier and keeps the others", () => {
        const modifiers = new StickyModifiers();
        modifiers.tap("meta");
        modifiers.tap("shift");
        modifiers.release("meta");
        expect(modifiers.mode("meta")).toBe("off");
        expect(modifiers.bits()).toBe(SHIFT);
    });
});
