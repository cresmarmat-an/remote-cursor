import {
    Format,
    cancel,
    checkPermissions,
    openAppSettings,
    requestPermissions,
    scan,
} from "@tauri-apps/plugin-barcode-scanner";
import { h } from "../../shared/dom";

// The plugin rejects with this text when a scan is cancelled.
const CANCELLED = "cancelled";
// Set on <html> while the camera shows through the transparent page.
const SCANNING_CLASS = "scanning";

export type ScanResult =
    | { kind: "scanned"; content: string }
    | { kind: "cancelled" }
    | { kind: "noPermission" }
    | { kind: "failed"; message: string };

let overlay: HTMLElement | null = null;
// Set by Cancel, so the rejection that follows reads as a cancel whatever its text.
let cancelledByUser = false;

/*
    Opens the camera behind the page and waits for a QR code. The page turns
    transparent and shows only a frame and a Cancel button, so the person always
    has a way out. Asks for camera access first when the phone has not granted it.
*/
export async function scanQrCode(): Promise<ScanResult> {
    try {
        if (!(await cameraAllowed())) {
            return { kind: "noPermission" };
        }
        cancelledByUser = false;
        showOverlay();
        const scanned = await scan({ formats: [Format.QRCode], windowed: true });
        return { kind: "scanned", content: scanned.content };
    } catch (error: unknown) {
        if (cancelledByUser || error === CANCELLED) {
            return { kind: "cancelled" };
        }
        return { kind: "failed", message: "The camera could not start. Add the PC by address instead." };
    } finally {
        hideOverlay();
    }
}

// Stops a scan that is still open; a no-op otherwise.
export function cancelScan(): void {
    if (overlay === null) {
        return;
    }
    cancelledByUser = true;
    hideOverlay();
    void cancel().catch(() => undefined);
}

export function openCameraSettings(): void {
    void openAppSettings().catch(() => undefined);
}

async function cameraAllowed(): Promise<boolean> {
    if ((await checkPermissions()) === "granted") {
        return true;
    }
    return (await requestPermissions()) === "granted";
}

function showOverlay(): void {
    hideOverlay();
    overlay = h("div", { className: "scan-overlay" }, [
        h("p", { className: "scan-title", text: "Point the camera at the QR code on your PC" }),
        h("div", { className: "scan-frame", attrs: { "aria-hidden": "true" } }),
        h("button", { text: "Cancel", onClick: cancelScan }),
    ]);
    document.documentElement.classList.add(SCANNING_CLASS);
    document.body.append(overlay);
}

function hideOverlay(): void {
    document.documentElement.classList.remove(SCANNING_CLASS);
    overlay?.remove();
    overlay = null;
}
