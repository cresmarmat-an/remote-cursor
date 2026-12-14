import { h } from "../../../shared/dom";
import type { App } from "../app";

/*
    The update notice on the start screen. Returns null when there is nothing to show, so a
    finished check never leaves an empty card behind.
*/
export function updateCard(app: App): HTMLElement | null {
    const status = app.updateStatus;
    switch (status.kind) {
        case "available":
            return card(`Version ${status.update.version} is out`, "It downloads here and Android asks you to confirm the install.", [
                h("button", { className: "primary", text: "Update", onClick: () => void app.installUpdate() }),
                h("button", { text: "Not now", onClick: () => app.dismissUpdate() }),
            ]);
        case "downloading":
            return card(`Downloading version ${status.update.version}`, "This can take a minute on slow Wi-Fi.", []);
        case "needsPermission":
            return card(
                "Allow Remote Cursor to install updates",
                "Turn on \"Allow from this source\" on the page that opened, then come back here.",
                [h("button", { className: "primary", text: "Try again", onClick: () => void app.installUpdate() })],
            );
        case "installerOpen":
            return card(
                `Installing version ${status.update.version}`,
                "Confirm in Android's installer. If it says the app isn't compatible, remove Remote Cursor once and install the new version from the release page.",
                [h("button", { text: "Open again", onClick: () => void app.installUpdate() })],
            );
        case "installFailed":
            return card(`Version ${status.update.version} didn't install`, status.message, [
                h("button", { className: "primary", text: "Try again", onClick: () => void app.installUpdate() }),
                h("button", { text: "Not now", onClick: () => app.dismissUpdate() }),
            ]);
        default:
            return null;
    }
}

function card(title: string, detail: string, actions: HTMLElement[]): HTMLElement {
    return h("section", { className: "card stack update-card", attrs: { role: "status" } }, [
        h("h2", { text: title }),
        h("p", { className: "muted small", text: detail }),
        ...(actions.length > 0 ? [h("div", { className: "row" }, actions)] : []),
    ]);
}
