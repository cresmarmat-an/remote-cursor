import { h } from "../../../shared/dom";
import {
    mainBlock,
    navigationBlock,
    numberPadBlock,
    type Block,
    type Cap,
    type PlacedCap,
} from "../keyboard-layout";
import type { ModifierName, StickyModifiers } from "../modifiers";
import { key, type InputEvent } from "../protocol";
import { pressable } from "./press";

type Send = (...events: InputEvent[]) => void;

interface FunctionCap {
    element: HTMLElement;
    label: HTMLElement;
    cap: Cap;
}

/*
    The full landscape keyboard. It shares its sticky modifiers with the portrait key bar,
    so a modifier set in one layout still applies after the phone turns.
*/
export class Keyboard {
    readonly element: HTMLElement;
    private readonly modifierCaps: Array<[ModifierName, HTMLElement]> = [];
    private readonly functionCaps: FunctionCap[] = [];

    constructor(
        private readonly send: Send,
        private readonly modifiers: StickyModifiers,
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

    // Brings modifier and Fn labels up to date, such as after a change in the other layout.
    refresh(): void {
        for (const [name, element] of this.modifierCaps) {
            const mode = this.modifiers.mode(name);
            element.classList.toggle("once", mode === "once");
            element.classList.toggle("locked", mode === "locked");
            element.setAttribute("aria-pressed", mode === "off" ? "false" : "true");
        }
        const fnOn = this.modifiers.mode("fn") !== "off";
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
        ]);
        element.style.gridColumn = `${placed.column} / span ${placed.columns}`;
        element.style.gridRow = `${placed.row} / span ${placed.rows}`;

        const action = cap.action;
        if (action.kind === "modifier") {
            element.classList.add("modifier");
            this.modifierCaps.push([action.name, element]);
            pressable(element, () => this.tapModifier(action.name), false);
            return element;
        }
        if (action.media !== undefined) {
            this.functionCaps.push({ element, label, cap });
        }
        pressable(
            element,
            () => {
                const fnOn = this.modifiers.mode("fn") !== "off";
                const target = fnOn && action.media !== undefined ? action.media.key : action.key;
                this.send(key(target, this.modifiers.consume()));
                this.refresh();
            },
            action.repeats,
        );
        return element;
    }

    /*
        Win works like the other modifiers, except that tapping it while it waits for a key
        presses Win on its own, which opens Start. Locking Win is rarely wanted; Start is.
    */
    private tapModifier(name: ModifierName): void {
        if (name === "meta" && this.modifiers.mode("meta") === "once") {
            this.modifiers.release("meta");
            this.send(key("Meta", this.modifiers.consume()));
        } else {
            this.modifiers.tap(name);
        }
        this.refresh();
    }
}
