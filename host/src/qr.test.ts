import { describe, expect, it } from "vitest";
import { create } from "qrcode";
import { modulePath } from "./qr";

describe("modulePath", () => {
    it("is empty when nothing is dark", () => {
        expect(modulePath(3, () => false)).toBe("");
    });

    it("joins a dark run into one rectangle, offset by the quiet zone", () => {
        const dark = new Set(["0,0", "0,1", "0,2", "2,1"]);
        expect(modulePath(3, (row, column) => dark.has(`${row},${column}`))).toBe("M4 4h3v1h-3zM5 6h1v1h-1z");
    });

    it("draws every dark module of a real code", () => {
        const { modules } = create("remotecursor://pair?v=1", { errorCorrectionLevel: "M" });
        let dark = 0;
        for (let row = 0; row < modules.size; row += 1) {
            for (let column = 0; column < modules.size; column += 1) {
                dark += modules.get(row, column);
            }
        }
        const path = modulePath(modules.size, (row, column) => modules.get(row, column) === 1);
        const drawn = Array.from(path.matchAll(/h(\d+)/g), (match) => Number(match[1])).reduce((total, width) => total + width, 0);
        expect(drawn).toBe(dark);
    });
});
