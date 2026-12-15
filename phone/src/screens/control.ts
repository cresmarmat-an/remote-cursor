import { h } from "../../../shared/dom";
import type { App, ScreenView } from "../app";
import { Keyboard } from "../controls/keyboard";
import { createScrollStrip } from "../controls/scroll-strip";
import { createTextCapture } from "../controls/text-capture";
import { createMouseButtons, createTrackpad, type ModifierHooks } from "../controls/trackpad";
import { icon, type IconName } from "../icons";
import { KeyState } from "../key-state";
import type { InputEvent } from "../protocol";
import { INPUT_MODES, type InputMode } from "../settings";

interface WakeLockHandle {
    release(): Promise<void>;
}

interface WakeLockApi {
    request(type: "screen"): Promise<WakeLockHandle>;
}

const LANDSCAPE = "(orientation: landscape)";

const MODE_ICONS: Record<InputMode, IconName> = {
    both: "keyboardAndMouse",
    keyboard: "keyboard",
    mouse: "mouse",
};

const MODE_NAMES: Record<InputMode, string> = {
    both: "keyboard and mouse",
    keyboard: "keyboard only",
    mouse: "mouse only",
};

/*
    The keyboard and trackpad for a connected PC. The input mode picks what fills the
    screen: both, the keyboard alone or the trackpad alone. Sideways, the keyboard sits
    above the trackpad; upright, the trackpad sits above the main keys.
*/
export function controlScreen(app: App): ScreenView {
    const send = (...events: InputEvent[]): void => {
        if (app.link.phase === "connected") {
            app.sender.push(...events);
        }
    };
    const keys = new KeyState();
    const keyboard = new Keyboard(send, keys);
    // Clicks and scrolls pick up held modifiers; the caps then show what was used up.
    const modifierHooks: ModifierHooks = {
        engage: (id) => {
            const events = keys.engage(id);
            keyboard.refresh();
            return events;
        },
        finish: (id) => {
            const events = keys.finish(id);
            keyboard.refresh();
            return events;
        },
    };
    const trackpad = createTrackpad(app.settings, send, modifierHooks);
    const mouseButtons = createMouseButtons(send, modifierHooks);
    keyboard.setKeypadsShown(app.settings.showKeypads);

    const iconButton = (name: IconName, label: string, onClick: () => void): HTMLButtonElement =>
        h("button", { className: "tool-button", attrs: { "aria-label": label, title: label }, onClick }, [icon(name)]);

    const modeButton = h("button", { className: "tool-button" });
    modeButton.addEventListener("click", () => {
        const index = INPUT_MODES.indexOf(app.settings.inputMode);
        const next = INPUT_MODES[(index + 1) % INPUT_MODES.length] ?? "both";
        app.saveSettings({ ...app.settings, inputMode: next });
        layout();
    });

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
            const taken = keys.takeForText();
            keyboard.refresh();
            return taken;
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

    const statusDot = h("span", { className: "dot" });
    const statusText = h("span", { className: "status-text" });
    const notice = h("div", { className: "notice", attrs: { hidden: "" } });
    const overlay = h("div", { className: "overlay", attrs: { hidden: "" } });

    const top = h("header", { className: "control-top" }, [
        h("div", { className: "top-side" }, [iconButton("disconnect", "Disconnect", () => app.disconnect()), modeButton]),
        h("div", { className: "status-pill" }, [statusDot, statusText]),
        h("div", { className: "top-side end" }, [
            phoneKeyboardButton,
            keypadsButton,
            iconButton("settings", "Settings", () => app.open({ kind: "settings" })),
        ]),
    ]);

    const padColumn = h("div", { className: "pad-column" }, [trackpad.element, mouseButtons]);
    const pointerDeck = h("div", { className: "pointer-deck" }, [createScrollStrip(app.settings, send), padColumn]);
    const deck = h("div", { className: "deck" });

    const element = h("div", { className: "screen control" }, [
        top,
        notice,
        h("div", { className: "deck-wrap" }, [deck, overlay]),
        capture.element,
    ]);

    // Places the keyboard and trackpad for the input mode and the way the phone is held.
    const landscape = window.matchMedia(LANDSCAPE);
    let shownMode: InputMode | null = null;
    function layout(): void {
        const mode = app.settings.inputMode;
        if (shownMode !== null && shownMode !== mode) {
            // Keys or buttons on a surface that goes away must not stay down on the PC.
            send(...keys.releaseAll());
            trackpad.reset();
        }
        shownMode = mode;
        element.classList.toggle("landscape", landscape.matches);
        element.classList.toggle("portrait", !landscape.matches);
        for (const each of INPUT_MODES) {
            element.classList.toggle(`mode-${each}`, each === mode);
        }
        const label = `Showing ${MODE_NAMES[mode]}. Tap to switch.`;
        modeButton.replaceChildren(icon(MODE_ICONS[mode]));
        modeButton.setAttribute("aria-label", label);
        modeButton.title = label;
        keypadsButton.hidden = mode === "mouse";
        phoneKeyboardButton.hidden = mode === "mouse";
        if (mode === "mouse") {
            capture.close();
            deck.replaceChildren(pointerDeck);
        } else if (mode === "keyboard") {
            deck.replaceChildren(keyboard.element);
        } else if (landscape.matches) {
            deck.replaceChildren(keyboard.element, pointerDeck);
        } else {
            deck.replaceChildren(pointerDeck, keyboard.element);
        }
        keyboard.refresh();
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
        keyboard.setLights(app.pcLocks);

        notice.toggleAttribute("hidden", !(app.elevatedWindow && link.phase === "connected"));
        notice.textContent =
            "The window in front on the PC runs as administrator, so Windows blocks input to it. Switch to another window, or use it on the PC itself.";

        if (link.phase === "connected") {
            overlay.toggleAttribute("hidden", true);
            return;
        }
        // The PC let go of everything when the connection ended.
        trackpad.reset();
        keys.reset();
        keyboard.refresh();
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

    /*
        Leaving the app, even for a moment, lets go of every key and button, so nothing
        stays held on the PC while no finger is on the phone. The screen is kept on while
        the app is in front, where supported.
    */
    let wakeLock: WakeLockHandle | null = null;
    const wakeLockApi = (navigator as Navigator & { wakeLock?: WakeLockApi }).wakeLock;
    const onVisibility = (): void => {
        if (document.visibilityState !== "visible") {
            const release = keys.releaseAll();
            if (app.link.phase === "connected") {
                app.sender.pushNow(...release);
            }
            trackpad.reset();
            keyboard.refresh();
            return;
        }
        if (wakeLockApi === undefined) {
            return;
        }
        wakeLockApi
            .request("screen")
            .then((handle) => {
                wakeLock = handle;
            })
            .catch(() => undefined);
    };
    document.addEventListener("visibilitychange", onVisibility);
    onVisibility();

    update();
    return {
        element,
        update,
        dispose: () => {
            send(...keys.releaseAll());
            landscape.removeEventListener("change", layout);
            document.removeEventListener("visibilitychange", onVisibility);
            void wakeLock?.release().catch(() => undefined);
            capture.close();
        },
    };
}
