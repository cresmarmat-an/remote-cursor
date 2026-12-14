import { h } from "../../../shared/dom";
import type { App, ScreenView } from "../app";
import { KeyControls } from "../controls/keys";
import { createTextCapture } from "../controls/text-capture";
import { createMouseButtons, createTrackpad } from "../controls/trackpad";
import type { InputEvent } from "../protocol";

interface WakeLockHandle {
    release(): Promise<void>;
}

interface WakeLockApi {
    request(type: "screen"): Promise<WakeLockHandle>;
}

// The trackpad, mouse buttons and keys for a connected PC.
export function controlScreen(app: App): ScreenView {
    const send = (...events: InputEvent[]): void => {
        if (app.link.phase === "connected") {
            app.sender.push(...events);
        }
    };
    const trackpad = createTrackpad(app.settings, send);
    const keys = new KeyControls(send);
    let showingKeys = false;

    const keyboardButton = h("button", { className: "key", text: "Keyboard" });
    const capture = createTextCapture(
        send,
        () => keys.takeModifiers(),
        (open) => keyboardButton.classList.toggle("locked", open),
    );
    keyboardButton.addEventListener("pointerdown", (event) => {
        // Keeps the field focused, so this button closes the keyboard instead of reopening it.
        event.preventDefault();
        if (capture.isOpen()) {
            capture.close();
        } else {
            capture.open();
        }
    });
    const keysButton = h("button", { className: "key", text: "More keys" });
    const panel = keys.panel();
    keysButton.addEventListener("click", () => {
        showingKeys = !showingKeys;
        keysButton.classList.toggle("locked", showingKeys);
        surface.replaceChildren(showingKeys ? panel : trackpad.element);
    });

    const statusDot = h("span", { className: "dot" });
    const title = h("span", { className: "host-name" });
    const subtitle = h("span", { className: "muted small" });
    const notice = h("div", { className: "notice", attrs: { hidden: "" } });
    const surface = h("div", { className: "surface" }, [trackpad.element]);
    const overlay = h("div", { className: "overlay", attrs: { hidden: "" } });

    const element = h("div", { className: "screen control" }, [
        h("header", { className: "bar" }, [
            statusDot,
            h("div", { className: "grow title-stack" }, [title, subtitle]),
            h("button", { className: "icon-button", text: "Settings", onClick: () => app.open({ kind: "settings" }) }),
            h("button", { className: "icon-button", text: "Disconnect", onClick: () => app.disconnect() }),
        ]),
        notice,
        h("div", { className: "surface-wrap" }, [surface, overlay]),
        createMouseButtons(send),
        keys.bar([keyboardButton, keysButton]),
        capture.element,
    ]);

    function update(): void {
        const link = app.link;
        statusDot.className = link.phase === "connected" ? "dot on" : "dot";
        title.textContent = link.hostName ?? "PC";
        if (link.phase === "connected") {
            subtitle.textContent =
                app.roundTripMs === null ? "Connected" : `Connected, ${app.roundTripMs.toFixed(0)} ms round trip`;
        } else if (link.phase === "reconnecting") {
            subtitle.textContent = "Connection dropped. Reconnecting...";
        } else if (link.phase === "connecting") {
            subtitle.textContent = "Connecting...";
        } else {
            subtitle.textContent = "Not connected";
        }

        notice.toggleAttribute("hidden", !(app.elevatedWindow && link.phase === "connected"));
        notice.textContent =
            "The window in front on the PC runs as administrator, so Windows blocks input to it. Switch to another window, or use it on the PC itself.";

        if (link.phase === "connected") {
            overlay.toggleAttribute("hidden", true);
            return;
        }
        trackpad.reset();
        keys.clear();
        overlay.toggleAttribute("hidden", false);
        if (link.phase === "closed") {
            overlay.replaceChildren(
                h("p", { text: link.failure?.message ?? "Disconnected from the PC." }),
                h("div", { className: "row" }, [
                    h("button", { className: "primary", text: "Try again", onClick: () => app.retryNow() }),
                    h("button", { text: "Back", onClick: () => app.disconnect() }),
                ]),
            );
        } else {
            overlay.replaceChildren(
                h("p", { text: link.phase === "reconnecting" ? "Reconnecting..." : "Connecting..." }),
            );
        }
    }

    // Keeps the phone screen on while it is being used as a trackpad, where supported.
    let wakeLock: WakeLockHandle | null = null;
    const wakeLockApi = (navigator as Navigator & { wakeLock?: WakeLockApi }).wakeLock;
    const holdScreenOn = (): void => {
        if (wakeLockApi === undefined || document.visibilityState !== "visible") {
            return;
        }
        wakeLockApi
            .request("screen")
            .then((handle) => {
                wakeLock = handle;
            })
            .catch(() => undefined);
    };
    document.addEventListener("visibilitychange", holdScreenOn);
    holdScreenOn();

    update();
    return {
        element,
        update,
        dispose: () => {
            document.removeEventListener("visibilitychange", holdScreenOn);
            void wakeLock?.release().catch(() => undefined);
            capture.close();
        },
    };
}
