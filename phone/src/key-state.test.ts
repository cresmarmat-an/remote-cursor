import { describe, expect, it } from "vitest";
import { KeyState } from "./key-state";
import { CTRL, keyState, RELEASE_ALL, SHIFT } from "./protocol";

const A = { Char: "a" } as const;

describe("KeyState", () => {
    it("sends plain keys as separate down and up", () => {
        const keys = new KeyState();
        expect(keys.keyDown("a", A)).toEqual([keyState(A, true)]);
        expect(keys.keyUp("a", A)).toEqual([keyState(A, false)]);
    });

    it("holds a modifier around keys pressed while it is held", () => {
        const keys = new KeyState();
        expect(keys.modifierDown("ShiftRight")).toEqual([]);
        expect(keys.keyDown("a", A)).toEqual([keyState("ShiftRight", true), keyState(A, true)]);
        expect(keys.keyUp("a", A)).toEqual([keyState(A, false)]);
        expect(keys.modifierUp("ShiftRight")).toEqual([keyState("ShiftRight", false)]);
        expect(keys.view("ShiftRight")).toEqual({ held: false, latch: "off" });
    });

    it("keeps left and right modifiers apart", () => {
        const keys = new KeyState();
        keys.modifierDown("ControlLeft");
        keys.modifierDown("ShiftLeft");
        expect(keys.keyDown("esc", "Escape")).toEqual([
            keyState("ControlLeft", true),
            keyState("ShiftLeft", true),
            keyState("Escape", true),
        ]);
    });

    it("latches a tapped modifier for one key, then locks it, then lets go", () => {
        const keys = new KeyState();
        keys.modifierDown("ControlLeft");
        expect(keys.modifierUp("ControlLeft")).toEqual([]);
        expect(keys.view("ControlLeft").latch).toBe("once");
        expect(keys.keyDown("c", { Char: "c" })).toEqual([keyState("ControlLeft", true), keyState({ Char: "c" }, true)]);
        expect(keys.keyUp("c", { Char: "c" })).toEqual([keyState({ Char: "c" }, false), keyState("ControlLeft", false)]);
        expect(keys.view("ControlLeft").latch).toBe("off");

        keys.modifierDown("ShiftLeft");
        keys.modifierUp("ShiftLeft");
        keys.modifierDown("ShiftLeft");
        keys.modifierUp("ShiftLeft");
        expect(keys.view("ShiftLeft").latch).toBe("locked");
        keys.keyDown("a", A);
        expect(keys.keyUp("a", A)).toEqual([keyState(A, false)]);
        keys.modifierDown("ShiftLeft");
        expect(keys.modifierUp("ShiftLeft")).toEqual([keyState("ShiftLeft", false)]);
    });

    it("opens Start when Win is tapped twice", () => {
        const keys = new KeyState();
        keys.modifierDown("Meta");
        keys.modifierUp("Meta");
        keys.modifierDown("Meta");
        expect(keys.modifierUp("Meta")).toEqual([keyState("Meta", true), keyState("Meta", false)]);
        expect(keys.view("Meta").latch).toBe("off");
    });

    it("applies latched modifiers to clicks and ends them with the click", () => {
        const keys = new KeyState();
        keys.modifierDown("ControlRight");
        keys.modifierUp("ControlRight");
        expect(keys.engage("click")).toEqual([keyState("ControlRight", true)]);
        expect(keys.finish("click")).toEqual([keyState("ControlRight", false)]);
    });

    it("gives typed text the active modifier bits once", () => {
        const keys = new KeyState();
        keys.modifierDown("ShiftLeft");
        keys.modifierUp("ShiftLeft");
        keys.modifierDown("ControlLeft");
        expect(keys.takeForText()).toEqual({ bits: SHIFT | CTRL, after: [] });
        expect(keys.view("ShiftLeft").latch).toBe("off");
        expect(keys.modifierUp("ControlLeft")).toEqual([]);
        expect(keys.takeForText()).toEqual({ bits: 0, after: [] });
    });

    it("turns on Fn without telling the PC", () => {
        const keys = new KeyState();
        keys.modifierDown("Fn");
        expect(keys.fnActive()).toBe(true);
        expect(keys.keyDown("f1", "VolumeMute")).toEqual([keyState("VolumeMute", true)]);
        expect(keys.modifierUp("Fn")).toEqual([]);
        expect(keys.fnActive()).toBe(false);
    });

    it("forgets everything on release all", () => {
        const keys = new KeyState();
        keys.modifierDown("AltLeft");
        keys.keyDown("tab", "Tab");
        expect(keys.releaseAll()).toEqual([RELEASE_ALL]);
        expect(keys.view("AltLeft")).toEqual({ held: false, latch: "off" });
        expect(keys.keyDown("a", A)).toEqual([keyState(A, true)]);
    });
});
