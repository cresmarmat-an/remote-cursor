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
    | { kind: "checking" }
    | { kind: "upToDate" }
    | { kind: "checkFailed"; message: string }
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

    // A failed timed check stays quiet: the next one runs in a few hours.
    private async check(): Promise<void> {
        if (this.status.kind === "installing" || this.status.kind === "dismissed" || this.status.kind === "checking") {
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

    // Asked for from Settings, so the answer shows even when nothing new is out.
    async checkNow(): Promise<void> {
        if (this.status.kind === "installing" || this.status.kind === "checking") {
            return;
        }
        this.status = { kind: "checking" };
        this.changed();
        try {
            const found = await invoke<AvailableUpdate | null>("check_update");
            this.status = found === null ? { kind: "upToDate" } : { kind: "available", update: found };
        } catch (error: unknown) {
            this.status = { kind: "checkFailed", message: messageOf(error, "GitHub could not be reached.") };
        }
        this.changed();
    }

    // One line for the Settings panel.
    summary(): string {
        const status = this.status;
        switch (status.kind) {
            case "none":
            case "dismissed":
                return "The app checks for a new version every few hours.";
            case "checking":
                return "Checking for a new version...";
            case "upToDate":
                return "This is the newest version.";
            case "checkFailed":
                return `The check didn't work: ${status.message}`;
            case "available":
                return `Version ${status.update.version} is out. Install it from the notice on the main page.`;
            case "installing":
                return `Downloading version ${status.update.version}...`;
            case "failed":
                return `Version ${status.update.version} didn't install: ${status.message}`;
        }
    }

    get busy(): boolean {
        return this.status.kind === "checking" || this.status.kind === "installing";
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
        if (
            status.kind === "none" ||
            status.kind === "dismissed" ||
            status.kind === "checking" ||
            status.kind === "upToDate" ||
            status.kind === "checkFailed"
        ) {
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
