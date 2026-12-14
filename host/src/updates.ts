/*
    The PC app's update notice. Rust finds and vets the release; this keeps track of what
    to show and calls back into Rust, which installs only the release it found itself.
*/

import { invoke } from "@tauri-apps/api/core";
import { h } from "../../shared/dom";

// How often the PC app asks GitHub again while it stays open.
const CHECK_EVERY_MS = 6 * 60 * 60 * 1000;

interface AvailableUpdate {
    version: string;
    releasePage: string;
}

type UpdateStatus =
    | { kind: "none" }
    | { kind: "available"; update: AvailableUpdate }
    | { kind: "installing"; update: AvailableUpdate }
    | { kind: "failed"; update: AvailableUpdate; message: string }
    | { kind: "dismissed" };

function messageOf(error: unknown, fallback: string): string {
    return typeof error === "string" && error.trim() !== "" ? error : fallback;
}

export class UpdateNotice {
    private status: UpdateStatus = { kind: "none" };

    constructor(private readonly changed: () => void) {}

    start(): void {
        void this.check();
        window.setInterval(() => void this.check(), CHECK_EVERY_MS);
    }

    // A failed check stays quiet: the next one runs in a few hours.
    private async check(): Promise<void> {
        if (this.status.kind === "installing" || this.status.kind === "dismissed") {
            return;
        }
        try {
            const found = await invoke<AvailableUpdate | null>("check_update");
            this.status = found === null ? { kind: "none" } : { kind: "available", update: found };
        } catch {
            return;
        }
        this.changed();
    }

    private async install(update: AvailableUpdate): Promise<void> {
        this.status = { kind: "installing", update };
        this.changed();
        try {
            // On success the app closes while the installer runs, so nothing follows.
            await invoke("install_update");
        } catch (error: unknown) {
            this.status = { kind: "failed", update, message: messageOf(error, "The update could not be installed.") };
            this.changed();
        }
    }

    private openReleasePage(update: AvailableUpdate): void {
        invoke("open_release_page").catch((error: unknown) => {
            this.status = { kind: "failed", update, message: messageOf(error, "The release page could not be opened.") };
            this.changed();
        });
    }

    view(): HTMLElement | null {
        const status = this.status;
        if (status.kind === "none" || status.kind === "dismissed") {
            return null;
        }
        const update = status.update;
        if (status.kind === "installing") {
            return h("section", { className: "notice update", attrs: { role: "status" } }, [
                h("p", { text: `Downloading Remote Cursor ${update.version}...` }),
                h("p", { className: "muted", text: "Windows will ask to allow the installer. Remote Cursor closes while it installs." }),
            ]);
        }
        const lines =
            status.kind === "failed"
                ? [h("p", { text: `Remote Cursor ${update.version} didn't install.` }), h("p", { className: "muted", text: status.message })]
                : [h("p", { text: `Remote Cursor ${update.version} is out.` })];
        return h("section", { className: "notice update", attrs: { role: "status" } }, [
            ...lines,
            h("div", { className: "row" }, [
                h("button", { className: "primary", text: "Install update", onClick: () => void this.install(update) }),
                h("button", { text: "Release page", onClick: () => this.openReleasePage(update) }),
                h("button", {
                    text: "Later",
                    onClick: () => {
                        this.status = { kind: "dismissed" };
                        this.changed();
                    },
                }),
            ]),
        ]);
    }
}
