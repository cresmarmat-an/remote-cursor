import { h } from "../../../shared/dom";

export interface DividerActions {
    // Where the finger is, from 0 at the top of `area` to 1 at its bottom.
    move(fraction: number): void;
    // The finger lifted; `move` will not be called again for this drag.
    release(): void;
}

/*
    A grip between two stacked panels that is dragged up or down to share the height
    between them. `area` is the element whose height the fraction is measured against.
*/
export function createDivider(area: () => HTMLElement, actions: DividerActions): HTMLElement {
    const element = h("div", {
        className: "layout-divider",
        attrs: { role: "separator", "aria-orientation": "horizontal", "aria-label": "Drag to resize the keyboard and trackpad" },
    }, [h("span", { className: "divider-grip" })]);
    let pointer: number | null = null;

    const fractionAt = (clientY: number): number => {
        const rect = area().getBoundingClientRect();
        return rect.height > 0 ? (clientY - rect.top) / rect.height : 0.5;
    };
    const lift = (event: PointerEvent): void => {
        if (event.pointerId !== pointer) {
            return;
        }
        pointer = null;
        element.classList.remove("down");
        actions.release();
    };

    element.addEventListener("pointerdown", (event) => {
        if (pointer !== null) {
            return;
        }
        event.preventDefault();
        pointer = event.pointerId;
        element.setPointerCapture(event.pointerId);
        element.classList.add("down");
    });
    element.addEventListener("pointermove", (event) => {
        if (event.pointerId === pointer) {
            actions.move(fractionAt(event.clientY));
        }
    });
    element.addEventListener("pointerup", lift);
    element.addEventListener("pointercancel", lift);
    element.addEventListener("lostpointercapture", lift);
    return element;
}
