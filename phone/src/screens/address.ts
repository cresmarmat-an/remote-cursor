import { h } from "../../../shared/dom";
import type { App, ScreenView } from "../app";

// For networks where the PC cannot be found automatically: type its address instead.
export function addressScreen(app: App): ScreenView {
    const input = h("input", {
        attrs: {
            type: "text",
            inputmode: "decimal",
            placeholder: "192.168.1.20:47824",
            autocomplete: "off",
            autocapitalize: "off",
            spellcheck: "false",
            "aria-label": "PC address",
        },
    });
    const error = h("p", { className: "error" });

    function next(): void {
        const address = input.value.trim();
        if (!/^[0-9a-fA-F.:[\]]+$/.test(address)) {
            error.textContent = "Type the address shown in Remote Cursor on the PC, such as 192.168.1.20:47824.";
            return;
        }
        app.replace({ kind: "pair", name: address, address });
    }

    input.addEventListener("keydown", (event) => {
        if (event.key === "Enter") {
            next();
        }
    });

    const element = h("div", { className: "screen" }, [
        h("header", { className: "bar" }, [
            h("button", { className: "icon-button", text: "Back", onClick: () => app.goBack() }),
            h("h1", { className: "grow", text: "Add by address" }),
        ]),
        h("section", { className: "card stack" }, [
            h("p", {
                className: "muted",
                text: "Remote Cursor on the PC shows its address under Pair a phone.",
            }),
            input,
            error,
            h("button", { className: "primary", text: "Continue", onClick: next }),
        ]),
    ]);
    window.setTimeout(() => input.focus(), 50);
    return { element };
}
