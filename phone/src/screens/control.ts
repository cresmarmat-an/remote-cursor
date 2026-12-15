import { h } from "../../../shared/dom";
import type { App, ScreenView } from "../app";
import { createDivider } from "../controls/divider";
import { Keyboard } from "../controls/keyboard";
import { LayoutEditor } from "../controls/layout-editor";
import { createScrollStrip } from "../controls/scroll-strip";
import { createTextCapture } from "../controls/text-capture";
import { createMouseButtons, createTrackpad, type ModifierHooks } from "../controls/trackpad";
import { pressFeedback } from "../haptics";
import { icon, type IconName } from "../../../shared/icons";
import { KeyState } from "../key-state";
import { clampShare, panelLayout, standardPanel, withPanel, type Facing, type PanelLayout } from "../layout";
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

// Puts `children` in `parent` in that order, leaving the page alone when they already are.
function arrange(parent: HTMLElement, children: readonly HTMLElement[]): void {
    const same = parent.children.length === children.length && children.every((child, index) => parent.children[index] === child);
    if (!same) {
        parent.replaceChildren(...children);
    }
}

/*
    The keyboard and trackpad for a connected PC. The input mode picks what fills the
    screen: both, the keyboard alone or the trackpad alone. The layout, a built-in preset
    or the user's own, places the panels for each way the phone is held.
*/
export function controlScreen(app: App): ScreenView {
    const send = (...events: InputEvent[]): void => {
        if (app.link.phase === "connected") {
            app.sender.push(...events);
        }
    };
    const keys = new KeyState();
    const feedback = pressFeedback(app.settings.vibrate);
    const keyboard = new Keyboard(send, keys, feedback);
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
    const mouseButtons = createMouseButtons(send, modifierHooks, feedback);
    const scrollStrip = createScrollStrip(app.settings, send, modifierHooks);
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

    const layoutButton = iconButton("layout", "Edit the layout", () => setEditing(true));

    const statusDot = h("span", { className: "dot" });
    const statusText = h("span", { className: "status-text" });
    const notice = h("div", { className: "notice", attrs: { hidden: "" } });
    const overlay = h("div", { className: "overlay", attrs: { hidden: "" } });

    const top = h("header", { className: "control-top" }, [
        h("div", { className: "top-side" }, [
            iconButton("disconnect", "Disconnect", () => app.disconnect()),
            modeButton,
            layoutButton,
        ]),
        h("div", { className: "status-pill" }, [statusDot, statusText]),
        h("div", { className: "top-side end" }, [
            phoneKeyboardButton,
            keypadsButton,
            iconButton("settings", "Settings", () => app.open({ kind: "settings" })),
        ]),
    ]);

    const padColumn = h("div", { className: "pad-column" });
    const pointerDeck = h("div", { className: "pointer-deck" });
    const deck = h("div", { className: "deck" });

    const landscape = window.matchMedia(LANDSCAPE);
    const facing = (): Facing => (landscape.matches ? "landscape" : "portrait");
    const currentPanel = (): PanelLayout => panelLayout(app.settings.layoutPreset, app.settings.customLayout, facing());

    // Saves an edit as the custom layout and shows it.
    const editLayout = (edit: (panel: PanelLayout) => PanelLayout): void => {
        const customLayout = withPanel(app.settings.layoutPreset, app.settings.customLayout, facing(), edit);
        app.saveSettings({ ...app.settings, layoutPreset: "custom", customLayout });
        layout();
    };
    const editor = new LayoutEditor({
        change: editLayout,
        reset: () => editLayout(() => standardPanel(facing())),
        done: () => setEditing(false),
    });

    // Dragging the bar shows the new split at once and saves it when the finger lifts.
    let draggedShare: number | null = null;
    const divider = createDivider(() => deck, {
        move: (fraction) => {
            const share = clampShare(currentPanel().keyboardFirst ? fraction : 1 - fraction);
            draggedShare = share;
            element.style.setProperty("--keyboard-share", String(share));
        },
        release: () => {
            const share = draggedShare;
            draggedShare = null;
            if (share !== null) {
                editLayout((panel) => ({ ...panel, keyboardShare: share }));
            }
        },
    });

    const element = h("div", { className: "screen control" }, [
        top,
        editor.element,
        notice,
        h("div", { className: "deck-wrap" }, [deck, overlay]),
        capture.element,
    ]);

    let editing = false;
    function setEditing(on: boolean): void {
        if (on) {
            // Nothing may stay held while the panels stop taking touches.
            send(...keys.releaseAll());
            trackpad.reset();
            capture.close();
        }
        editing = on;
        layout();
    }

    // Places the panels for the input mode, the layout and the way the phone is held.
    let shownMode: InputMode | null = null;
    function layout(): void {
        const mode = app.settings.inputMode;
        if (shownMode !== null && shownMode !== mode) {
            // Keys or buttons on a surface that goes away must not stay down on the PC.
            send(...keys.releaseAll());
            trackpad.reset();
        }
        shownMode = mode;
        if (mode === "keyboard") {
            // Keys alone have nothing to arrange.
            editing = false;
        }
        const panel = currentPanel();
        element.classList.toggle("landscape", landscape.matches);
        element.classList.toggle("portrait", !landscape.matches);
        element.classList.toggle("editing", editing);
        for (const each of INPUT_MODES) {
            element.classList.toggle(`mode-${each}`, each === mode);
        }
        element.style.setProperty("--keyboard-share", String(panel.keyboardShare));
        element.style.setProperty("--trackpad-width", mode === "both" ? `${panel.trackpadWidth * 100}%` : "100%");

        const label = `Showing ${MODE_NAMES[mode]}. Tap to switch.`;
        modeButton.replaceChildren(icon(MODE_ICONS[mode]));
        modeButton.setAttribute("aria-label", label);
        modeButton.title = label;
        // Upright with the trackpad, the keypads never fit, so their button would do nothing.
        keypadsButton.hidden = mode === "mouse" || (mode === "both" && !landscape.matches);
        phoneKeyboardButton.hidden = mode === "mouse";
        layoutButton.hidden = mode === "keyboard";
        top.hidden = editing;
        editor.element.hidden = !editing;
        if (editing) {
            editor.show(panel, facing(), mode);
        }
        if (mode === "mouse") {
            capture.close();
        }

        const buttons = panel.buttonsPlace === "off" ? [] : [mouseButtons];
        arrange(padColumn, panel.buttonsPlace === "above" ? [...buttons, trackpad.element] : [trackpad.element, ...buttons]);
        const strip = panel.stripSide === "off" ? [] : [scrollStrip];
        arrange(pointerDeck, panel.stripSide === "right" ? [padColumn, ...strip] : [...strip, padColumn]);
        if (mode === "mouse") {
            arrange(deck, [pointerDeck]);
        } else if (mode === "keyboard") {
            arrange(deck, [keyboard.element]);
        } else if (panel.keyboardFirst) {
            arrange(deck, [keyboard.element, divider, pointerDeck]);
        } else {
            arrange(deck, [pointerDeck, divider, keyboard.element]);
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
