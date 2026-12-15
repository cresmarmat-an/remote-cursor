import { h } from "../../../shared/dom";
import type { PressFeedback } from "../haptics";
import type { KeyState, Modifier } from "../key-state";
import {
    mainBlock,
    navigationBlock,
    numberPadBlock,
    type Block,
    type Cap,
    type LockLight,
    type PlacedCap,
} from "../keyboard-layout";
import type { InputEvent, Key } from "../protocol";
import { holdable } from "./press";

type Send = (...events: InputEvent[]) => void;

// Which lock keys are on at the PC, as it last reported.
export type LockLights = Readonly<Record<LockLight, boolean>>;

interface FunctionCap {
    element: HTMLElement;
    label: HTMLElement;
    cap: Cap;
}

/*
    The on-screen keyboard: a main block, a navigation block and a number pad. Every key
    goes down when touched and up when let go, so holding a key repeats it on the PC and
    holding Alt while tapping Tab walks through windows.
*/
export class Keyboard {
    readonly element: HTMLElement;
    private readonly modifierCaps: Array<[Modifier, HTMLElement]> = [];
    private readonly functionCaps: FunctionCap[] = [];
    private readonly lightCaps: Array<[LockLight, HTMLElement]> = [];
    private nextId = 0;

    constructor(
        private readonly send: Send,
        private readonly keys: KeyState,
        private readonly feedback: PressFeedback,
    ) {
        this.element = h("div", { className: "keyboard" }, [
            this.block(mainBlock(), "key-block main-keys"),
            this.block(navigationBlock(), "key-block nav-keys"),
            this.block(numberPadBlock(), "key-block number-pad"),
        ]);
    }

    setKeypadsShown(shown: boolean): void {
        this.element.classList.toggle("compact", !shown);
    }

    setLights(lights: LockLights): void {
        for (const [light, element] of this.lightCaps) {
            element.classList.toggle("lit", lights[light]);
        }
    }

    // Brings modifier and Fn labels up to date with the key state.
    refresh(): void {
        for (const [name, element] of this.modifierCaps) {
            const { held, latch } = this.keys.view(name);
            element.classList.toggle("held", held);
            element.classList.toggle("once", latch === "once");
            element.classList.toggle("locked", latch === "locked");
            element.setAttribute("aria-pressed", held || latch !== "off" ? "true" : "false");
        }
        const fnOn = this.keys.fnActive();
        for (const { element, label, cap } of this.functionCaps) {
            const media = cap.action.kind === "key" ? cap.action.media : undefined;
            const showMedia = fnOn && media !== undefined;
            label.textContent = showMedia ? media.label : cap.label;
            element.classList.toggle("media", showMedia);
        }
    }

    private block(block: Block, className: string): HTMLElement {
        const element = h("div", { className });
        element.style.gridTemplateColumns = `repeat(${block.columns}, minmax(0, 1fr))`;
        element.style.gridTemplateRows = `repeat(${block.rows}, minmax(0, 1fr))`;
        for (const placed of block.caps) {
            element.append(this.capElement(placed));
        }
        return element;
    }

    private capElement(placed: PlacedCap): HTMLElement {
        const { cap } = placed;
        const label = h("span", { className: "cap-label", text: cap.label });
        const element = h("button", { className: "cap", attrs: { "aria-label": cap.label } }, [
            cap.shifted === undefined ? null : h("span", { className: "cap-shifted", text: cap.shifted }),
            label,
            cap.light === undefined ? null : h("span", { className: "cap-light" }),
        ]);
        element.style.gridColumn = `${placed.column} / span ${placed.columns}`;
        element.style.gridRow = `${placed.row} / span ${placed.rows}`;
        if (cap.light !== undefined) {
            this.lightCaps.push([cap.light, element]);
        }

        const action = cap.action;
        if (action.kind === "modifier") {
            element.classList.add("modifier");
            this.modifierCaps.push([action.name, element]);
            holdable(
                element,
                () => {
                    this.feedback();
                    this.update(this.keys.modifierDown(action.name));
                },
                () => this.update(this.keys.modifierUp(action.name)),
            );
            return element;
        }
        if (action.media !== undefined) {
            this.functionCaps.push({ element, label, cap });
        }
        const id = `cap-${this.nextId++}`;
        // The key chosen on touch down, so Fn changing mid-press cannot leave a key stuck.
        let pressed: Key | null = null;
        holdable(
            element,
            () => {
                this.feedback();
                pressed = this.keys.fnActive() && action.media !== undefined ? action.media.key : action.key;
                this.update(this.keys.keyDown(id, pressed));
            },
            () => {
                if (pressed !== null) {
                    this.update(this.keys.keyUp(id, pressed));
                    pressed = null;
                }
            },
        );
        return element;
    }

    private update(events: InputEvent[]): void {
        if (events.length > 0) {
            this.send(...events);
        }
        this.refresh();
    }
}
