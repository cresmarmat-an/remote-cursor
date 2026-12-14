import { describe, expect, it } from "vitest";
import { key, text } from "./protocol";
import { applyModifiers, changeToEvents, diffText } from "./typing";

describe("diffText", () => {
    it("finds typed and deleted characters", () => {
        expect(diffText("_", "_a")).toEqual({ removed: 0, inserted: "a" });
        expect(diffText("_ab", "_a")).toEqual({ removed: 1, inserted: "" });
        expect(diffText("_", "")).toEqual({ removed: 1, inserted: "" });
    });

    it("handles autocorrect replacing a word", () => {
        expect(diffText("_teh", "_the ")).toEqual({ removed: 2, inserted: "he " });
    });

    it("never splits an emoji", () => {
        expect(diffText("_😀", "_😃")).toEqual({ removed: 1, inserted: "😃" });
    });
});

describe("changeToEvents", () => {
    it("sends backspaces then text", () => {
        expect(changeToEvents({ removed: 2, inserted: "hi" })).toEqual([
            key("Backspace"),
            key("Backspace"),
            text("hi"),
        ]);
    });

    it("turns line breaks and tabs into keys", () => {
        expect(changeToEvents({ removed: 0, inserted: "a\nb\tc" })).toEqual([
            text("a"),
            key("Enter"),
            text("b"),
            key("Tab"),
            text("c"),
        ]);
    });

    it("drops other control characters and splits long text", () => {
        expect(changeToEvents({ removed: 0, inserted: "\u0007" })).toEqual([]);
        const long = "x".repeat(300);
        expect(changeToEvents({ removed: 0, inserted: long })).toEqual([
            text("x".repeat(256)),
            text("x".repeat(44)),
        ]);
    });

    it("does nothing for no change", () => {
        expect(changeToEvents({ removed: 0, inserted: "" })).toEqual([]);
    });
});

describe("applyModifiers", () => {
    it("puts held modifiers on the first character or key", () => {
        expect(applyModifiers([text("c")], 1)).toEqual([key({ Char: "c" }, 1)]);
        expect(applyModifiers([text("cat")], 1)).toEqual([key({ Char: "c" }, 1), text("at")]);
        expect(applyModifiers([key("Backspace"), text("x")], 1)).toEqual([key("Backspace", 1), text("x")]);
    });

    it("leaves input alone without modifiers", () => {
        expect(applyModifiers([text("c")], 0)).toEqual([text("c")]);
        expect(applyModifiers([], 1)).toEqual([]);
    });
});
