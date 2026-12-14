import { h } from "../../../shared/dom";
import type { App, ScreenView } from "../app";

const CODE_LENGTH = 6;

// Asks for the 6-digit code the PC shows, then pairs and connects.
export function pairScreen(app: App, name: string, address: string): ScreenView {
    let busy = false;
    const input = h("input", {
        className: "code-input",
        attrs: {
            type: "text",
            inputmode: "numeric",
            autocomplete: "one-time-code",
            maxlength: String(CODE_LENGTH),
            placeholder: "000000",
            "aria-label": "Pairing code",
        },
    });
    const message = h("p", { className: "error", attrs: { role: "alert" } });
    const submit = h("button", { className: "primary", text: "Pair", onClick: () => void pair() });

    async function pair(): Promise<void> {
        const code = input.value.replace(/\D/g, "");
        if (busy) {
            return;
        }
        if (code.length !== CODE_LENGTH) {
            message.textContent = "Type the 6 digits shown on the PC.";
            return;
        }
        busy = true;
        submit.disabled = true;
        submit.textContent = "Pairing...";
        message.textContent = "";
        const failure = await app.pair(address, code);
        busy = false;
        submit.disabled = false;
        submit.textContent = "Pair";
        if (failure !== null) {
            message.textContent = failure.message;
            input.value = "";
            input.focus();
        }
    }

    input.addEventListener("input", () => {
        const digits = input.value.replace(/\D/g, "").slice(0, CODE_LENGTH);
        input.value = digits;
        if (digits.length === CODE_LENGTH) {
            void pair();
        }
    });

    const element = h("div", { className: "screen" }, [
        h("header", { className: "bar" }, [
            h("button", { className: "icon-button", text: "Back", onClick: () => app.goBack() }),
            h("h1", { className: "grow", text: "Pair with PC" }),
        ]),
        h("section", { className: "card stack" }, [
            h("div", {}, [h("div", { className: "host-name", text: name }), h("div", { className: "muted small", text: address })]),
            h("p", { text: "Type the code shown in Remote Cursor on this PC." }),
            input,
            message,
            submit,
        ]),
    ]);
    window.setTimeout(() => input.focus(), 50);
    return { element };
}
