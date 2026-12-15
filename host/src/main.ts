import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { h, required } from "../../shared/dom";
import { buildPairingLink } from "../../shared/pairing-link";
import { formatPairingCode, manualAddresses, timeAgo } from "./format";
import { qrCode } from "./qr";
import { icon } from "../../shared/icons";
import { SettingsPanel } from "./settings-panel";
import type { StateView } from "./state";
import { UpdateNotice } from "./updates";

const STATE_EVENT = "state";
const CLOCK_REFRESH_MS = 30_000;
const ACTIVITY_SHOWN = 8;

const app = required("app", HTMLElement);
const hostNameLabel = required("host-name", HTMLParagraphElement);
const headerActions = required("header-actions", HTMLDivElement);

let current: StateView | null = null;
// A phone whose Remove button was pressed once and now asks to be pressed again.
let confirmingRemoval: string | null = null;
let actionError: string | null = null;
const updateNotice = new UpdateNotice(() => {
    render();
    settingsPanel.refresh();
});
const settingsPanel = new SettingsPanel(document.documentElement, updateNotice);
document.body.append(settingsPanel.element);

// The connected phone at a glance, beside the Settings button.
const linkStatus = h("p", { className: "link-status", attrs: { role: "status" } });
headerActions.append(
    linkStatus,
    h("button", { className: "icon-button", attrs: { "aria-haspopup": "dialog" }, onClick: () => settingsPanel.open() }, [
        icon("settings"),
        h("span", { text: "Settings" }),
    ]),
);

function showLinkStatus(state: StateView | null): void {
    const phone = state?.connected ?? null;
    linkStatus.replaceChildren(
        h("span", { className: phone === null ? "dot" : "dot on" }),
        h("span", { className: "link-name", text: phone === null ? "No phone connected" : phone.deviceName }),
    );
    linkStatus.title = phone === null ? "No phone connected" : `Connected to ${phone.deviceName}`;
    linkStatus.hidden = state === null || state.fatalError !== null;
}

function nowSeconds(): number {
    return Date.now() / 1000;
}

// Runs a command and shows its error, if any, under the pairing card.
async function run(command: string, args: Record<string, unknown> = {}): Promise<void> {
    try {
        await invoke(command, args);
        actionError = null;
    } catch (error: unknown) {
        actionError = typeof error === "string" ? error : "That did not work. Please try again.";
    }
    render();
}

function notices(state: StateView): HTMLElement[] {
    const list: HTMLElement[] = [];
    if (state.publicNetwork) {
        list.push(
            h("section", { className: "notice" }, [
                h("p", {
                    text: "This PC is on a Public network, so Windows Firewall blocks phones from reaching it.",
                }),
                h("p", { text: "Set this network to Private, or connect to a network you trust." }),
                h("button", {
                    text: "Open network settings",
                    onClick: () => void run("open_network_settings"),
                }),
            ]),
        );
    }
    if (state.protectedWindow) {
        list.push(
            h("section", { className: "notice" }, [
                h("p", {
                    text: "The window in front runs as administrator. Windows does not let Remote Cursor control it. Click another window to carry on.",
                }),
            ]),
        );
    }
    if (state.discoveryError !== null) {
        list.push(
            h("section", { className: "notice" }, [
                h("p", { text: state.discoveryError }),
                h("p", { text: "Phones can still connect by typing an address shown below." }),
            ]),
        );
    }
    return list;
}

function pairingCard(state: StateView): HTMLElement {
    const addresses = manualAddresses(state.addresses, state.port);
    const code = state.pairingCode ?? "";
    const link = state.pairingLocked ? null : buildPairingLink({ hostName: state.hostName, addresses, code });
    const codeBlock = state.pairingLocked
        ? h("p", {
              className: "notice bad",
              text: "Pairing is paused after too many wrong codes. Make a new code when you are ready.",
          })
        : h("div", { className: "pairing" }, [
              link !== null && h("div", { className: "qr-tile" }, [qrCode(link, "Pairing QR code")]),
              h("div", { className: "pairing-code" }, [
                  h("span", { className: "muted small", text: "Or type this code" }),
                  h("p", { className: "code", text: formatPairingCode(code) }),
              ]),
          ]);
    return h("section", { className: "card" }, [
        h("h2", { text: "Pair a phone" }),
        codeBlock,
        h("p", {
            className: "muted",
            text: "Open Remote Cursor on your phone and tap Scan QR code. Both need to be on the same Wi-Fi.",
        }),
        h("div", { className: "row" }, [
            h("button", { text: "New code", onClick: () => void run("renew_code") }),
        ]),
        addresses.length > 0 &&
            h("p", { className: "muted" }, [
                "If your phone does not list this PC, add it by address: ",
                h("span", { className: "address", text: addresses.join(", ") }),
            ]),
        actionError !== null && h("p", { className: "error", text: actionError }),
    ]);
}

function connectedCard(state: StateView): HTMLElement {
    const connected = state.connected;
    if (connected === null) {
        return h("section", { className: "card" }, [
            h("h2", { text: "Connected phone" }),
            h("div", { className: "row" }, [
                h("span", { className: "dot" }),
                h("span", { className: "muted", text: "No phone connected" }),
            ]),
        ]);
    }
    return h("section", { className: "card" }, [
        h("h2", { text: "Connected phone" }),
        h("div", { className: "row" }, [
            h("span", { className: "dot on" }),
            h("div", { className: "grow" }, [
                h("div", { text: connected.deviceName }),
                h("div", {
                    className: "muted",
                    text: `Connected ${timeAgo(connected.since, nowSeconds())}`,
                }),
            ]),
            h("button", { text: "Disconnect", onClick: () => void run("disconnect_phone") }),
        ]),
    ]);
}

function devicesCard(state: StateView): HTMLElement {
    if (state.devices.length === 0) {
        return h("section", { className: "card" }, [
            h("h2", { text: "Paired phones" }),
            h("p", { className: "muted", text: "None yet." }),
        ]);
    }
    const items = state.devices.map((device) => {
        const confirming = confirmingRemoval === device.id;
        return h("li", {}, [
            h("div", { className: "grow" }, [
                h("div", { text: device.name }),
                h("div", { className: "muted", text: `Paired ${timeAgo(device.pairedAt, nowSeconds())}` }),
            ]),
            h("button", {
                className: "danger",
                text: confirming ? "Remove for good" : "Remove",
                onClick: () => {
                    if (!confirming) {
                        confirmingRemoval = device.id;
                        render();
                        return;
                    }
                    confirmingRemoval = null;
                    void run("remove_device", { id: device.id });
                },
            }),
        ]);
    });
    return h("section", { className: "card" }, [
        h("h2", { text: "Paired phones" }),
        h("ul", { className: "list" }, items),
    ]);
}

function activityCard(state: StateView): HTMLElement | null {
    if (state.activity.length === 0) {
        return null;
    }
    const items = state.activity
        .slice(0, ACTIVITY_SHOWN)
        .map((entry) =>
            h("li", {}, [
                h("time", { text: timeAgo(entry.at, nowSeconds()) }),
                h("span", { className: "grow", text: entry.text }),
            ]),
        );
    return h("section", { className: "card" }, [
        h("h2", { text: "Activity" }),
        h("ul", { className: "list activity" }, items),
    ]);
}

function render(): void {
    const state = current;
    showLinkStatus(state);
    if (state === null) {
        app.replaceChildren(h("p", { className: "muted", text: "Starting..." }));
        return;
    }
    if (state.fatalError !== null) {
        hostNameLabel.textContent = "";
        app.replaceChildren(
            h("section", { className: "notice bad" }, [
                h("p", { text: "Remote Cursor could not start." }),
                h("p", { text: state.fatalError }),
            ]),
        );
        return;
    }
    hostNameLabel.textContent = state.hostName;
    hostNameLabel.title = state.hostName;
    if (confirmingRemoval !== null && !state.devices.some((device) => device.id === confirmingRemoval)) {
        confirmingRemoval = null;
    }
    const update = updateNotice.view();
    // The activity list scrolls by itself; a redraw must not jump it back to the top.
    const activityScroll = app.querySelector(".activity")?.scrollTop ?? 0;
    const activity = activityCard(state);
    app.replaceChildren(
        ...(update === null ? [] : [update]),
        ...notices(state),
        h("div", { className: "columns" }, [
            h("div", { className: "column pairing-column" }, [pairingCard(state)]),
            h("div", { className: "column status-column" }, [
                connectedCard(state),
                devicesCard(state),
                ...(activity === null ? [] : [activity]),
            ]),
        ]),
    );
    const activityList = app.querySelector(".activity");
    if (activityList !== null) {
        activityList.scrollTop = activityScroll;
    }
}

async function start(): Promise<void> {
    render();
    // Listen first so no change is lost between the first read and the subscription.
    await listen<StateView>(STATE_EVENT, (event) => {
        current = event.payload;
        render();
    });
    current = await invoke<StateView>("get_state");
    render();
    window.setInterval(render, CLOCK_REFRESH_MS);
    updateNotice.start();
}

start().catch((error: unknown) => {
    app.replaceChildren(
        h("section", { className: "notice bad" }, [
            h("p", { text: "The window could not reach Remote Cursor." }),
            h("p", { text: String(error) }),
        ]),
    );
});
