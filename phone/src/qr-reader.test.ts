import { describe, expect, it } from "vitest";
import { create } from "qrcode";
import { buildPairingLink } from "../../shared/pairing-link";
import { cameraFailure, readFrame, sampleArea, SAMPLE_SIDE } from "./qr-reader";

const QUIET_ZONE = 4;

// Draws text as a QR code into RGBA pixels, the way a camera frame would hold it.
function qrPixels(text: string, moduleSize: number): { pixels: Uint8ClampedArray; side: number } {
    const { modules } = create(text, { errorCorrectionLevel: "M" });
    const side = (modules.size + QUIET_ZONE * 2) * moduleSize;
    const pixels = new Uint8ClampedArray(side * side * 4).fill(255);
    for (let row = 0; row < modules.size; row += 1) {
        for (let column = 0; column < modules.size; column += 1) {
            if (modules.get(row, column) !== 1) {
                continue;
            }
            for (let y = 0; y < moduleSize; y += 1) {
                for (let x = 0; x < moduleSize; x += 1) {
                    const px = (column + QUIET_ZONE) * moduleSize + x;
                    const py = (row + QUIET_ZONE) * moduleSize + y;
                    const offset = (py * side + px) * 4;
                    pixels[offset] = 0;
                    pixels[offset + 1] = 0;
                    pixels[offset + 2] = 0;
                }
            }
        }
    }
    return { pixels, side };
}

const LINK = { hostName: "WORK-PC", addresses: ["192.168.1.20:47824"], code: "482913" };

describe("readFrame", () => {
    it("reads a pairing code shown on the PC", () => {
        const { pixels, side } = qrPixels(buildPairingLink(LINK) ?? "", 4);
        expect(readFrame(pixels, side, side)).toEqual({ kind: "pairing", link: LINK });
    });

    it("tells a different QR code apart from a pairing code", () => {
        const { pixels, side } = qrPixels("https://example.com/menu", 4);
        expect(readFrame(pixels, side, side)).toEqual({ kind: "other" });
    });

    it("treats a cut-off or tampered pairing code as some other code", () => {
        const text = buildPairingLink(LINK) ?? "";
        for (const broken of [text.slice(0, 30), text.replace("482913", "48291"), text.replace("v=1", "v=9")]) {
            const { pixels, side } = qrPixels(broken, 4);
            expect(readFrame(pixels, side, side)).toEqual({ kind: "other" });
        }
    });

    it("finds nothing in a blank or noisy frame", () => {
        const side = 120;
        const blank = new Uint8ClampedArray(side * side * 4).fill(255);
        expect(readFrame(blank, side, side)).toEqual({ kind: "none" });
        let seed = 7;
        const noise = blank.map(() => {
            seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648;
            return seed % 256;
        });
        expect(readFrame(noise, side, side)).toEqual({ kind: "none" });
    });

    it("rejects pixel buffers that do not match the size", () => {
        expect(readFrame(new Uint8ClampedArray(12), 0, 0)).toEqual({ kind: "none" });
        expect(readFrame(new Uint8ClampedArray(12), 2, 2)).toEqual({ kind: "none" });
    });
});

describe("sampleArea", () => {
    it("waits until the video has a size", () => {
        expect(sampleArea(0, 0)).toBeNull();
        expect(sampleArea(Number.NaN, 720)).toBeNull();
    });

    it("takes the centered square and scales it down", () => {
        expect(sampleArea(1280, 720)).toEqual({ sourceX: 280, sourceY: 0, sourceSide: 720, side: SAMPLE_SIDE });
        expect(sampleArea(480, 640)).toEqual({ sourceX: 0, sourceY: 80, sourceSide: 480, side: 480 });
    });
});

describe("cameraFailure", () => {
    function named(name: string): Error {
        const error = new Error("camera");
        error.name = name;
        return error;
    }

    it("asks for permission when the camera was refused", () => {
        expect(cameraFailure(named("NotAllowedError"))).toEqual({ kind: "noPermission" });
    });

    it("explains a missing or busy camera", () => {
        expect(cameraFailure(named("NotFoundError")).kind).toBe("failed");
        expect(cameraFailure(named("NotReadableError"))).toMatchObject({ kind: "failed" });
    });

    it("never throws on odd values", () => {
        for (const value of [undefined, null, "cancelled", 42, {}]) {
            expect(cameraFailure(value).kind).toBe("failed");
        }
    });
});
