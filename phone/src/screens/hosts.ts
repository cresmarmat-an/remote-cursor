import { h } from "../../../shared/dom";
import { api, type FoundHost, type PairedHost } from "../api";
import type { App, ScreenView } from "../app";
import { lastUsedLabel } from "../time";
import logoUrl from "../../../assets/brand/icon-256.png";

// The start screen: paired PCs, PCs found on this Wi-Fi, and ways to add one.
export function hostsScreen(app: App): ScreenView {
    let paired: PairedHost[] = [];
    let found: FoundHost[] = [];
    let searching = false;
    let searchError: string | null = null;
    let notice: string | null = null;
    let confirmingForget: string | null = null;
    let disposed = false;

    const body = h("div", { className: "stack" });
    const element = h("div", { className: "screen" }, [
        h("header", { className: "bar" }, [
            h("img", { className: "logo", attrs: { src: logoUrl, alt: "", width: "30", height: "30" } }),
            h("h1", { className: "grow", text: "Remote Cursor" }),
            h("button", {
                className: "icon-button",
                text: "Settings",
                onClick: () => app.open({ kind: "settings" }),
            }),
        ]),
        body,
    ]);

    function pairedRow(host: PairedHost): HTMLElement {
        const available = found.some((candidate) => candidate.hostId === host.hostId);
        const confirming = confirmingForget === host.hostId;
        return h("li", { className: "host" }, [
            h(
                "button",
                { className: "host-main", onClick: () => void app.connectTo(host) },
                [
                    h("span", { className: available ? "dot on" : "dot" }),
                    h("span", { className: "grow" }, [
                        h("span", { className: "host-name", text: host.name }),
                        h("span", {
                            className: "muted small",
                            text: available ? "On this Wi-Fi" : lastUsedLabel(host.lastUsed, Date.now() / 1000),
                        }),
                    ]),
                ],
            ),
            h("button", {
                className: "danger small-button",
                text: confirming ? "Forget for good" : "Forget",
                onClick: () => {
                    if (!confirming) {
                        confirmingForget = host.hostId;
                        render();
                        return;
                    }
                    confirmingForget = null;
                    api.forgetHost(host.hostId)
                        .then(loadPaired)
                        .catch((error: unknown) => {
                            notice = String(error);
                            render();
                        });
                },
            }),
        ]);
    }

    function foundRow(host: FoundHost): HTMLElement {
        return h("li", { className: "host" }, [
            h(
                "button",
                {
                    className: "host-main",
                    onClick: () => app.open({ kind: "pair", name: host.name, address: host.address }),
                },
                [
                    h("span", { className: "dot on" }),
                    h("span", { className: "grow" }, [
                        h("span", { className: "host-name", text: host.name }),
                        h("span", { className: "muted small", text: "Tap to pair" }),
                    ]),
                ],
            ),
        ]);
    }

    function render(): void {
        if (disposed) {
            return;
        }
        const newHosts = found.filter((host) => !paired.some((known) => known.hostId === host.hostId));
        const sections: HTMLElement[] = [];
        if (notice !== null) {
            sections.push(h("p", { className: "notice", text: notice }));
        }
        if (paired.length > 0) {
            sections.push(
                h("section", { className: "card" }, [
                    h("h2", { text: "Your PCs" }),
                    h("ul", { className: "list" }, paired.map(pairedRow)),
                ]),
            );
        }
        const searchStatus = searching
            ? h("p", { className: "muted", text: "Looking for PCs on this Wi-Fi..." })
            : searchError !== null
              ? h("p", { className: "error", text: searchError })
              : newHosts.length === 0
                ? h("p", {
                      className: "muted",
                      text:
                          paired.length === 0
                              ? "No PCs found yet. Open Remote Cursor on your PC and make sure both are on the same Wi-Fi."
                              : "No new PCs found.",
                  })
                : null;
        sections.push(
            h("section", { className: "card" }, [
                h("h2", { text: "Pair a PC on this Wi-Fi" }),
                searchStatus,
                newHosts.length > 0 && h("ul", { className: "list" }, newHosts.map(foundRow)),
                h("div", { className: "row" }, [
                    h("button", { text: "Search again", onClick: () => void search() }),
                    h("button", { text: "Add by address", onClick: () => app.open({ kind: "address" }) }),
                ]),
            ]),
        );
        body.replaceChildren(...sections);
    }

    async function loadPaired(): Promise<void> {
        paired = await api.pairedHosts();
        render();
    }

    async function search(): Promise<void> {
        if (searching) {
            return;
        }
        searching = true;
        searchError = null;
        render();
        try {
            found = await api.findHosts();
        } catch (error: unknown) {
            searchError = typeof error === "string" ? error : "Could not search this network.";
        } finally {
            searching = false;
            render();
        }
    }

    render();
    void (async () => {
        notice = await api.startupNotice();
        await loadPaired();
        await search();
    })().catch((error: unknown) => {
        notice = String(error);
        render();
    });

    return {
        element,
        dispose: () => {
            disposed = true;
        },
    };
}
