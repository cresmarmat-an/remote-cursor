// Typed calls into the Rust side (phone/src-tauri/src/commands.rs) and its events.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { InputEvent } from "./protocol";
import type { Orientation } from "./settings";

export interface FoundHost {
    hostId: string;
    name: string;
    address: string;
    paired: boolean;
}

export interface PairedHost {
    hostId: string;
    name: string;
    lastAddress: string;
    lastUsed: number;
}

export type FailureKind =
    | "wrongCode"
    | "pairingLocked"
    | "forgotten"
    | "versionMismatch"
    | "unreachable"
    | "lost"
    | "other";

export interface LinkFailure {
    kind: FailureKind;
    message: string;
}

export interface LinkStateEvent {
    state: "connecting" | "connected" | "closed";
    hostId: string | null;
    hostName: string | null;
    failure: LinkFailure | null;
}

export interface PcNotice {
    elevatedWindow: boolean;
}

// Which lock keys are on at the PC.
export interface PcLocks {
    capsLock: boolean;
    numLock: boolean;
    scrollLock: boolean;
}

// Screen edges covered by the system bars, camera cutout and phone keyboard, in CSS pixels.
export interface SafeArea {
    top: number;
    right: number;
    bottom: number;
    left: number;
}

const FAILURE_KINDS: readonly FailureKind[] = [
    "wrongCode",
    "pairingLocked",
    "forgotten",
    "versionMismatch",
    "unreachable",
    "lost",
    "other",
];

// Reads a rejected command as a failure the screen can show.
export function asFailure(error: unknown): LinkFailure {
    if (typeof error === "object" && error !== null) {
        const fields = error as Record<string, unknown>;
        const kind = fields["kind"];
        const message = fields["message"];
        if (typeof message === "string" && FAILURE_KINDS.some((known) => known === kind)) {
            return { kind: kind as FailureKind, message };
        }
    }
    return { kind: "other", message: typeof error === "string" ? error : "Something went wrong. Please try again." };
}

export type InstallStart = "started" | "needsPermission" | "unsupported";

export interface AvailableUpdate {
    version: string;
    releasePage: string;
}

export const api = {
    startupNotice: (): Promise<string | null> => invoke("startup_notice"),
    pairedHosts: (): Promise<PairedHost[]> => invoke("paired_hosts"),
    findHosts: (): Promise<FoundHost[]> => invoke("find_hosts"),
    pair: (address: string, code: string, deviceName: string): Promise<PairedHost> =>
        invoke("pair", { address, code, deviceName }),
    connect: (hostId: string, deviceName: string): Promise<string> => invoke("connect", { hostId, deviceName }),
    disconnect: (): Promise<void> => invoke("disconnect"),
    forgetHost: (hostId: string): Promise<void> => invoke("forget_host", { hostId }),
    sendInput: (events: InputEvent[]): Promise<void> => invoke("send_input", { events }),
    setOrientation: (mode: Orientation): Promise<void> => invoke("set_orientation", { mode }),
    safeArea: (): Promise<SafeArea> => invoke("safe_area"),
    checkUpdate: (): Promise<AvailableUpdate | null> => invoke("check_update"),
    installUpdate: (): Promise<InstallStart> => invoke("install_update"),
    onLinkState: (handler: (event: LinkStateEvent) => void): Promise<UnlistenFn> =>
        listen<LinkStateEvent>("link", (event) => handler(event.payload)),
    onRoundTrip: (handler: (millis: number) => void): Promise<UnlistenFn> =>
        listen<number>("round-trip", (event) => handler(event.payload)),
    onPcNotice: (handler: (notice: PcNotice) => void): Promise<UnlistenFn> =>
        listen<PcNotice>("pc-notice", (event) => handler(event.payload)),
    onPcLocks: (handler: (locks: PcLocks) => void): Promise<UnlistenFn> =>
        listen<PcLocks>("pc-locks", (event) => handler(event.payload)),
};
