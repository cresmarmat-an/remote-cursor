/*
    Where an app update stands, from the check through to Android's installer. Pure state
    changes, so the screens and tests share one definition of what each step means.
*/

import type { AvailableUpdate, InstallStart } from "./api";

export type UpdateStatus =
    | { kind: "unknown" }
    | { kind: "checking" }
    | { kind: "upToDate" }
    | { kind: "checkFailed"; message: string }
    | { kind: "available"; update: AvailableUpdate }
    | { kind: "downloading"; update: AvailableUpdate }
    // Android needs the person to allow installs from this app; its settings page is open.
    | { kind: "needsPermission"; update: AvailableUpdate }
    // Android's installer is open and asks the person to confirm.
    | { kind: "installerOpen"; update: AvailableUpdate }
    | { kind: "installFailed"; update: AvailableUpdate; message: string }
    | { kind: "dismissed"; update: AvailableUpdate };

export function afterCheck(found: AvailableUpdate | null): UpdateStatus {
    return found === null ? { kind: "upToDate" } : { kind: "available", update: found };
}

export function afterInstallStart(update: AvailableUpdate, start: InstallStart): UpdateStatus {
    switch (start) {
        case "started":
            return { kind: "installerOpen", update };
        case "needsPermission":
            return { kind: "needsPermission", update };
        case "unsupported":
            return {
                kind: "installFailed",
                update,
                message: "This device can't install updates from the app. Get the new version from the release page.",
            };
    }
}

// The update a status is about, when there is one the person can still act on.
export function pendingUpdate(status: UpdateStatus): AvailableUpdate | null {
    switch (status.kind) {
        case "available":
        case "downloading":
        case "needsPermission":
        case "installerOpen":
        case "installFailed":
            return status.update;
        default:
            return null;
    }
}

export function errorMessage(error: unknown, fallback: string): string {
    if (typeof error === "string" && error.trim() !== "") {
        return error;
    }
    if (error instanceof Error && error.message.trim() !== "") {
        return error.message;
    }
    return fallback;
}
