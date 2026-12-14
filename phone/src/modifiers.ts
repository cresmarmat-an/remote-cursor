/*
    Sticky modifier keys for the key bar and the full keyboard. Tapping a modifier once
    holds it for the next key only; tapping it again locks it until tapped a third time.
*/

import { ALT, CTRL, META, SHIFT } from "./protocol";

export type ModifierName = "ctrl" | "alt" | "shift" | "meta";
export type ModifierMode = "off" | "once" | "locked";

export const MODIFIER_BITS: Readonly<Record<ModifierName, number>> = {
    ctrl: CTRL,
    alt: ALT,
    shift: SHIFT,
    meta: META,
};

const NEXT_MODE: Readonly<Record<ModifierMode, ModifierMode>> = {
    off: "once",
    once: "locked",
    locked: "off",
};

export class StickyModifiers {
    private readonly modes = new Map<ModifierName, ModifierMode>();

    mode(name: ModifierName): ModifierMode {
        return this.modes.get(name) ?? "off";
    }

    tap(name: ModifierName): ModifierMode {
        const next = NEXT_MODE[this.mode(name)];
        this.modes.set(name, next);
        return next;
    }

    // The bits to send with the next key.
    bits(): number {
        let bits = 0;
        for (const [name, mode] of this.modes) {
            if (mode !== "off") {
                bits |= MODIFIER_BITS[name];
            }
        }
        return bits;
    }

    // Takes the bits for a key press and lets go of the one-shot modifiers.
    consume(): number {
        const bits = this.bits();
        for (const [name, mode] of this.modes) {
            if (mode === "once") {
                this.modes.set(name, "off");
            }
        }
        return bits;
    }

    clear(): void {
        this.modes.clear();
    }
}
