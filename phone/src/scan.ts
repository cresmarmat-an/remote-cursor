import { h } from "../../shared/dom";
import type { PairingLink } from "../../shared/pairing-link";
import { cameraFailure, readFrame, sampleArea, type ScanFailure } from "./qr-reader";

// How often a frame is decoded. Faster gains little and warms the phone.
const DECODE_INTERVAL_MS = 120;
const CAMERA_LOST = "The camera stopped. Try again, or type the code instead.";
const OTHER_CODE_HINT = "That QR code is not from Remote Cursor. Point at the code in the Remote Cursor window on your PC.";

export type ScanResult = { kind: "scanned"; link: PairingLink } | { kind: "cancelled" } | ScanFailure;

interface ActiveScan {
    finish: (result: ScanResult) => void;
}

let active: ActiveScan | null = null;

/*
    Opens the back camera inside the app and reads frames until a Remote Cursor
    pairing code shows up or the person cancels. Everything runs in the page, so a
    camera problem turns into a message instead of closing the app. The camera is
    always released before the promise settles.
*/
export function scanPairingCode(): Promise<ScanResult> {
    cancelScan();
    return new Promise<ScanResult>((resolve) => {
        const view = scanView();
        let stream: MediaStream | null = null;
        let timer: number | null = null;
        let settled = false;

        const finish = (result: ScanResult): void => {
            if (settled) {
                return;
            }
            settled = true;
            active = null;
            if (timer !== null) {
                window.clearTimeout(timer);
            }
            for (const track of stream?.getTracks() ?? []) {
                track.stop();
            }
            document.removeEventListener("visibilitychange", onHidden);
            view.root.remove();
            resolve(result);
        };
        const onHidden = (): void => {
            if (document.visibilityState === "hidden") {
                finish({ kind: "cancelled" });
            }
        };

        active = { finish };
        view.cancel.addEventListener("click", () => finish({ kind: "cancelled" }));
        document.addEventListener("visibilitychange", onHidden);
        document.body.append(view.root);

        const decodeNext = (): void => {
            timer = null;
            if (settled) {
                return;
            }
            let reading: ReturnType<typeof decodeFrame>;
            try {
                reading = decodeFrame(view.video, view.canvas);
            } catch {
                finish({ kind: "failed", message: CAMERA_LOST });
                return;
            }
            if (reading?.kind === "pairing") {
                finish({ kind: "scanned", link: reading.link });
                return;
            }
            view.hint.textContent = reading?.kind === "other" ? OTHER_CODE_HINT : "";
            timer = window.setTimeout(decodeNext, DECODE_INTERVAL_MS);
        };

        void openCamera()
            .then(async (opened) => {
                if (settled) {
                    // Cancelled while the camera was starting: release it straight away.
                    for (const track of opened.getTracks()) {
                        track.stop();
                    }
                    return;
                }
                stream = opened;
                // Another app can take the camera mid-scan; stop then instead of reading blank frames.
                for (const track of opened.getVideoTracks()) {
                    track.addEventListener("ended", () => finish({ kind: "failed", message: CAMERA_LOST }));
                }
                view.video.srcObject = opened;
                await view.video.play();
                decodeNext();
            })
            .catch((error: unknown) => finish(cameraFailure(error)));
    });
}

// Closes a scan that is still open; a no-op otherwise.
export function cancelScan(): void {
    active?.finish({ kind: "cancelled" });
}

async function openCamera(): Promise<MediaStream> {
    if (!window.isSecureContext || navigator.mediaDevices === undefined) {
        throw Object.assign(new Error("No camera access in this page."), { name: "NotFoundError" });
    }
    return navigator.mediaDevices.getUserMedia({
        audio: false,
        video: { facingMode: { ideal: "environment" }, width: { ideal: 1280 }, height: { ideal: 720 } },
    });
}

function decodeFrame(video: HTMLVideoElement, canvas: HTMLCanvasElement): ReturnType<typeof readFrame> | null {
    const area = sampleArea(video.videoWidth, video.videoHeight);
    const context = canvas.getContext("2d", { willReadFrequently: true });
    if (area === null || context === null) {
        return null;
    }
    if (canvas.width !== area.side) {
        canvas.width = area.side;
        canvas.height = area.side;
    }
    context.drawImage(video, area.sourceX, area.sourceY, area.sourceSide, area.sourceSide, 0, 0, area.side, area.side);
    const image = context.getImageData(0, 0, area.side, area.side);
    return readFrame(image.data, area.side, area.side);
}

interface ScanView {
    root: HTMLElement;
    video: HTMLVideoElement;
    canvas: HTMLCanvasElement;
    hint: HTMLElement;
    cancel: HTMLButtonElement;
}

function scanView(): ScanView {
    const video = h("video", { className: "scan-video", attrs: { playsinline: "", muted: "", autoplay: "" } });
    video.muted = true;
    const canvas = h("canvas", { attrs: { hidden: "" } });
    const hint = h("p", { className: "scan-hint", attrs: { role: "status" } });
    const cancel = h("button", { text: "Cancel" });
    const root = h("div", { className: "scan-overlay", attrs: { role: "dialog", "aria-label": "Scan QR code" } }, [
        video,
        canvas,
        h("div", { className: "scan-layer" }, [
            h("p", { className: "scan-title", text: "Point the camera at the QR code on your PC" }),
            h("div", { className: "scan-frame", attrs: { "aria-hidden": "true" } }),
            hint,
            cancel,
        ]),
    ]);
    return { root, video, canvas, hint, cancel };
}
