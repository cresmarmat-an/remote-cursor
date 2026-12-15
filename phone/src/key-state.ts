/*
    Makes the on-screen keys behave like a physical keyboard. Keys go down when touched and
    up when let go, so the PC sees real presses and repeats held keys itself.

    Modifiers (left and right Shift, Ctrl, Alt and Win, plus Fn) can be held like real
    ones, or tapped to latch them, since a touch screen makes holding two keys awkward:
    - A modifier held while another key or a click happens goes down on the PC first and
      up when let go, as on a hardware keyboard.
    - A modifier tapped on its own latches: once for the next key, then locked, then off.
      A latched modifier goes down on the PC just before the key it applies to.
    - Win tapped twice presses Win on its own, which opens Start.
    Fn never reaches the PC; it turns some function keys into media keys.
*/

import { ALT, CTRL, keyState, META, RELEASE_ALL, SHIFT, type InputEvent, type Key } from "./protocol";

export type ModifierKey =
    | "ShiftLeft"
    | "ShiftRight"
    | "ControlLeft"
    | "ControlRight"
    | "AltLeft"
    | "AltRight"
    | "Meta"
    | "MetaRight";

export type Modifier = ModifierKey | "Fn";
export type Latch = "off" | "once" | "locked";

export const MODIFIER_BITS: Readonly<Record<ModifierKey, number>> = {
    ShiftLeft: SHIFT,
    ShiftRight: SHIFT,
    ControlLeft: CTRL,
    ControlRight: CTRL,
    AltLeft: ALT,
    AltRight: ALT,
    Meta: META,
    MetaRight: META,
};

const NEXT_LATCH: Readonly<Record<Latch, Latch>> = { off: "once", once: "locked", locked: "off" };

export function isModifierKey(name: Modifier): name is ModifierKey {
    return name !== "Fn";
}

// What the screen shows on a modifier cap.
export interface ModifierView {
    held: boolean;
    latch: Latch;
}

export class KeyState {
    // Modifiers under a finger, and whether they took part in a chord while held.
    private readonly held = new Map<Modifier, { chorded: boolean }>();
    private readonly latches = new Map<Modifier, Latch>();
    // Modifiers that are down on the PC.
    private readonly down = new Set<ModifierKey>();
    // One-shot latches waiting for the key that used them to come up.
    private readonly spentBy = new Map<Modifier, string>();

    view(name: Modifier): ModifierView {
        return { held: this.held.has(name), latch: this.latch(name) };
    }

    // True while Fn is held or latched.
    fnActive(): boolean {
        return this.held.has("Fn") || this.latch("Fn") !== "off";
    }

    // A finger touched a modifier. Nothing is sent until it is used or let go.
    modifierDown(name: Modifier): InputEvent[] {
        this.held.set(name, { chorded: false });
        return [];
    }

    // A finger left a modifier: the end of a chord, or a tap that changes its latch.
    modifierUp(name: Modifier): InputEvent[] {
        const touch = this.held.get(name);
        if (touch === undefined) {
            return [];
        }
        this.held.delete(name);
        if (touch.chorded) {
            return this.liftIfUnused(name);
        }
        if (name === "Meta" || name === "MetaRight") {
            if (this.latch(name) === "once") {
                this.setLatch(name, "off");
                return [...this.liftIfUnused(name), keyState(name, true), keyState(name, false)];
            }
        }
        const next = NEXT_LATCH[this.latch(name)];
        this.setLatch(name, next);
        this.spentBy.delete(name);
        return next === "off" ? this.liftIfUnused(name) : [];
    }

    // A non-modifier key went down. `id` names this press so its release can be matched.
    keyDown(id: string, key: Key): InputEvent[] {
        return [...this.engage(id), keyState(key, true)];
    }

    keyUp(id: string, key: Key): InputEvent[] {
        return [keyState(key, false), ...this.finish(id)];
    }

    // Puts active modifiers down for a click or scroll; `finish` with the same id ends it.
    engage(id: string): InputEvent[] {
        const events: InputEvent[] = [];
        for (const [name, touch] of this.held) {
            touch.chorded = true;
            events.push(...this.press(name));
        }
        for (const [name, latch] of this.latches) {
            if (latch === "off") {
                continue;
            }
            events.push(...this.press(name));
            if (latch === "once" && !this.spentBy.has(name)) {
                this.spentBy.set(name, id);
            }
        }
        return events;
    }

    // Lets go of one-shot latches that the press named `id` used.
    finish(id: string): InputEvent[] {
        const events: InputEvent[] = [];
        for (const [name, owner] of [...this.spentBy]) {
            if (owner !== id) {
                continue;
            }
            this.spentBy.delete(name);
            if (this.latch(name) === "once") {
                this.setLatch(name, "off");
                events.push(...this.liftIfUnused(name));
            }
        }
        return events;
    }

    /*
        Modifiers for text typed with the phone's own keyboard, which arrives as whole
        presses. Returns the bits for the first character, and lets go of one-shot latches.
        The PC skips bits for modifiers it already holds.
    */
    takeForText(): { bits: number; after: InputEvent[] } {
        let bits = 0;
        const after: InputEvent[] = [];
        for (const [name, touch] of this.held) {
            touch.chorded = true;
            bits |= isModifierKey(name) ? MODIFIER_BITS[name] : 0;
        }
        for (const [name, latch] of [...this.latches]) {
            if (latch === "off") {
                continue;
            }
            bits |= isModifierKey(name) ? MODIFIER_BITS[name] : 0;
            if (latch === "once") {
                this.setLatch(name, "off");
                this.spentBy.delete(name);
                after.push(...this.liftIfUnused(name));
            }
        }
        return { bits, after };
    }

    // Forgets everything and tells the PC to let go of all keys and buttons.
    releaseAll(): InputEvent[] {
        this.held.clear();
        this.latches.clear();
        this.down.clear();
        this.spentBy.clear();
        return [RELEASE_ALL];
    }

    // Forgets everything without telling the PC, for when the connection is gone anyway.
    reset(): void {
        this.held.clear();
        this.latches.clear();
        this.down.clear();
        this.spentBy.clear();
    }

    private latch(name: Modifier): Latch {
        return this.latches.get(name) ?? "off";
    }

    private setLatch(name: Modifier, latch: Latch): void {
        if (latch === "off") {
            this.latches.delete(name);
        } else {
            this.latches.set(name, latch);
        }
    }

    private press(name: Modifier): InputEvent[] {
        if (!isModifierKey(name) || this.down.has(name)) {
            return [];
        }
        this.down.add(name);
        return [keyState(name, true)];
    }

    // Lifts a modifier on the PC unless a finger or a latch still holds it.
    private liftIfUnused(name: Modifier): InputEvent[] {
        if (!isModifierKey(name) || !this.down.has(name)) {
            return [];
        }
        if (this.held.has(name) || this.latch(name) !== "off") {
            return [];
        }
        this.down.delete(name);
        return [keyState(name, false)];
    }
}
