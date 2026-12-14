import { h } from "../../../shared/dom";
import type { App, ScreenView } from "../app";
import { Keyboard } from "../controls/keyboard";
import { KeyControls } from "../controls/keys";
import { createScrollStrip } from "../controls/scroll-strip";
import { createTextCapture } from "../controls/text-capture";
import { createMouseButtons, createTrackpad } from "../controls/trackpad";
import { icon, type IconName } from "../icons";
import { StickyModifiers } from "../modifiers";
import type { InputEvent } from "../protocol";

interface WakeLockHandle {
    release(): Promise<void>;
}

interface WakeLockApi {
    request(type: "screen"): Promise<WakeLockHandle>;
}

const LANDSCAPE = "(orientation: landscape)";

/*
    The trackpad and keys for a connected PC. Held sideways it shows the full keyboard
    above the trackpad; held upright it shows the trackpad with a key bar, since a full
    keyboard is too small to hit at that width.
*/
export function controlScreen(app: App): ScreenView {
    const send = (...events: InputEvent[]): void => {
        if (app.link.phase === "connected") {
            app.sender.push(...events);
        }
    };
    const modifiers = new StickyModifiers();
    const trackpad = createTrackpad(app.settings, send);
    const keyboard = new Keyboard(send, modifiers);
    const keys = new KeyControls(send, modifiers);
    keyboard.setKeypadsShown(app.settings.showKeypads);

    const iconButton = (name: IconName, label: string, onClick: () => void): HTMLButtonElement =>
        h("button", { className: "tool-button", attrs: { "aria-label": label, title: label }, onClick }, [icon(name)]);

    const keypadsButton = iconButton("keypads", "Show or hide the navigation keys and number pad", () => {
        const showKeypads = !app.settings.showKeypads;
        app.saveSettings({ ...app.settings, showKeypads });
        keyboard.setKeypadsShown(showKeypads);
        keypadsButton.classList.toggle("locked", showKeypads);
    });
    keypadsButton.classList.toggle("locked", app.settings.showKeypads);

    const phoneKeyboardButton = h(
        "button",
        { className: "tool-button", attrs: { "aria-label": "Type with the phone keyboard", title: "Type with the phone keyboard" } },
        [icon("phoneKeyboard")],
    );
    const capture = createTextCapture(
        send,
        () => {
            const bits = modifiers.consume();
            refreshKeys();
            return bits;
        },
        (open) => phoneKeyboardButton.classList.toggle("locked", open),
    );
    phoneKeyboardButton.addEventListener("pointerdown", (event) => {
        // Keeps the field focused, so this button closes the keyboard instead of reopening it.
        event.preventDefault();
        if (capture.isOpen()) {
            capture.close();
        } else {
            capture.open();
        }
    });

    let showingPanel = false;
    const morePanel = keys.panel();
    const moreKeysButton = h("button", { className: "key", text: "More keys" });
    moreKeysButton.addEventListener("click", () => {
        showingPanel = !showingPanel;
        moreKeysButton.classList.toggle("locked", showingPanel);
        portraitSurface.replaceChildren(showingPanel ? morePanel : trackpad.element);
    });
    const portraitKeyboardButton = h("button", { className: "key", text: "Keyboard" });
    portraitKeyboardButton.addEventListener("pointerdown", (event) => {
        event.preventDefault();
        if (capture.isOpen()) {
            capture.close();
        } else {
            capture.open();
        }
    });

    const statusDot = h("span", { className: "dot" });
    const statusText = h("span", { className: "status-text" });
    const notice = h("div", { className: "notice", attrs: { hidden: "" } });
    const overlay = h("div", { className: "overlay", attrs: { hidden: "" } });

    const top = h("header", { className: "control-top" }, [
        h("div", { className: "top-side" }, [iconButton("disconnect", "Disconnect", () => app.disconnect())]),
        h("div", { className: "status-pill" }, [statusDot, statusText]),
        h("div", { className: "top-side end" }, [
            phoneKeyboardButton,
            keypadsButton,
            iconButton("settings", "Settings", () => app.open({ kind: "settings" })),
        ]),
    ]);

    const mouseButtons = createMouseButtons(send);
    const padColumn = h("div", { className: "pad-column" });
    const pointerDeck = h("div", { className: "pointer-deck" }, [createScrollStrip(app.settings, send), padColumn]);
    const portraitSurface = h("div", { className: "surface" });
    const portraitBar = keys.bar([portraitKeyboardButton, moreKeysButton]);
    // Only worth saying when the screen is free to turn.
    const portraitHint = h("p", { className: "muted small center", text: "Turn your phone sideways for the full keyboard." });
    portraitHint.hidden = app.settings.orientation !== "auto";
    const deck = h("div", { className: "deck" });

    const element = h("div", { className: "screen control" }, [
        top,
        notice,
        h("div", { className: "deck-wrap" }, [deck, overlay]),
        capture.element,
    ]);

    function refreshKeys(): void {
        keyboard.refresh();
        keys.refresh();
    }

    // Moves the shared trackpad and controls into the layout that fits the phone's turn.
    const landscape = window.matchMedia(LANDSCAPE);
    function layout(): void {
        element.classList.toggle("landscape", landscape.matches);
        if (landscape.matches) {
            showingPanel = false;
            moreKeysButton.classList.remove("locked");
            padColumn.replaceChildren(trackpad.element, mouseButtons);
            deck.replaceChildren(keyboard.element, pointerDeck);
        } else {
            portraitSurface.replaceChildren(trackpad.element);
            padColumn.replaceChildren(portraitSurface, mouseButtons);
            deck.replaceChildren(pointerDeck, portraitBar, portraitHint);
        }
        refreshKeys();
    }
    landscape.addEventListener("change", layout);
    layout();

    function update(): void {
        const link = app.link;
        statusDot.className = link.phase === "connected" ? "dot on" : "dot";
        const host = link.hostName ?? "PC";
        if (link.phase === "connected") {
            const latency = app.roundTripMs === null ? "" : ` · ${app.roundTripMs.toFixed(0)} ms`;
            statusText.textContent = `Connected · ${host}${latency}`;
        } else if (link.phase === "reconnecting") {
            statusText.textContent = `Reconnecting · ${host}`;
        } else if (link.phase === "connecting") {
            statusText.textContent = `Connecting · ${host}`;
        } else {
            statusText.textContent = `Not connected · ${host}`;
        }

        notice.toggleAttribute("hidden", !(app.elevatedWindow && link.phase === "connected"));
        notice.textContent =
            "The window in front on the PC runs as administrator, so Windows blocks input to it. Switch to another window, or use it on the PC itself.";

        if (link.phase === "connected") {
            overlay.toggleAttribute("hidden", true);
            return;
        }
        trackpad.reset();
        modifiers.clear();
        refreshKeys();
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
            overlay.replaceChildren(h("p", { text: link.phase === "reconnecting" ? "Reconnecting..." : "Connecting..." }));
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
            landscape.removeEventListener("change", layout);
            document.removeEventListener("visibilitychange", holdScreenOn);
            void wakeLock?.release().catch(() => undefined);
            capture.close();
        },
    };
}
