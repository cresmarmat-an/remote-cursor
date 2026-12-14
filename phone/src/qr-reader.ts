/*
    Pure parts of the QR scanner, kept apart from the camera so they can be tested:
    where to sample each video frame, how to read a pairing code from its pixels,
    and how to explain a camera error.
*/
import jsQR from "jsqr";
import { parsePairingLink, type PairingLink } from "../../shared/pairing-link";

// Frames are scaled down to this side before decoding; a QR code on a PC screen needs far less.
export const SAMPLE_SIDE = 640;

export type FrameReading =
    | { kind: "none" }
    | { kind: "other" }
    | { kind: "pairing"; link: PairingLink };

export type ScanFailure =
    | { kind: "noPermission" }
    | { kind: "failed"; message: string };

export interface SampleArea {
    sourceX: number;
    sourceY: number;
    sourceSide: number;
    side: number;
}

/*
    The centered square of the video that the on-screen frame marks, and the size
    to scale it to. Returns null until the video reports its size.
*/
export function sampleArea(videoWidth: number, videoHeight: number): SampleArea | null {
    if (!(videoWidth > 0 && videoHeight > 0)) {
        return null;
    }
    const sourceSide = Math.min(videoWidth, videoHeight);
    return {
        sourceX: Math.floor((videoWidth - sourceSide) / 2),
        sourceY: Math.floor((videoHeight - sourceSide) / 2),
        sourceSide,
        side: Math.min(sourceSide, SAMPLE_SIDE),
    };
}

// Reads RGBA pixels. "other" means a QR code was found but it is not a Remote Cursor pairing code.
export function readFrame(pixels: Uint8ClampedArray, width: number, height: number): FrameReading {
    if (width <= 0 || height <= 0 || pixels.length !== width * height * 4) {
        return { kind: "none" };
    }
    const code = jsQR(pixels, width, height, { inversionAttempts: "dontInvert" });
    if (code === null) {
        return { kind: "none" };
    }
    const link = parsePairingLink(code.data);
    return link === null ? { kind: "other" } : { kind: "pairing", link };
}

// Turns what getUserMedia rejected with into something to tell the person.
export function cameraFailure(error: unknown): ScanFailure {
    // DOMException is not an Error subclass in every WebView, so read the name directly.
    const name =
        typeof error === "object" && error !== null && typeof (error as { name?: unknown }).name === "string"
            ? (error as { name: string }).name
            : "";
    switch (name) {
        case "NotAllowedError":
        case "SecurityError":
            return { kind: "noPermission" };
        case "NotFoundError":
        case "OverconstrainedError":
            return { kind: "failed", message: "This phone has no camera that can scan. Type the code instead." };
        case "NotReadableError":
        case "AbortError":
            return {
                kind: "failed",
                message: "Another app is using the camera. Close it and try again, or type the code instead.",
            };
        default:
            return { kind: "failed", message: "The camera could not start. Type the code instead." };
    }
}
