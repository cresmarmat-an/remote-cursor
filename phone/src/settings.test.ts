import { describe, expect, it } from "vitest";
import { cleanName, defaultSettings, parseSettings, phoneNameFromUserAgent } from "./settings";

const defaults = defaultSettings("Pixel 7");

describe("parseSettings", () => {
    it("falls back to defaults for missing or broken saves", () => {
        expect(parseSettings(null, defaults)).toEqual(defaults);
        expect(parseSettings("{oops", defaults)).toEqual(defaults);
        expect(parseSettings("42", defaults)).toEqual(defaults);
    });

    it("keeps good values and replaces bad ones", () => {
        const saved = JSON.stringify({
            phoneName: "  My phone ",
            pointerSpeed: 2.5,
            scrollSpeed: 99,
            naturalScrolling: false,
            tapToClick: "yes",
            showKeypads: false,
        });
        expect(parseSettings(saved, defaults)).toEqual({
            phoneName: "My phone",
            pointerSpeed: 2.5,
            scrollSpeed: 1,
            naturalScrolling: false,
            tapToClick: true,
            showKeypads: false,
        });
    });

    it("refuses an empty name", () => {
        expect(parseSettings(JSON.stringify({ phoneName: "\u0007 " }), defaults).phoneName).toBe("Pixel 7");
    });
});

describe("cleanName", () => {
    it("drops control characters and stays within 64 bytes", () => {
        expect(cleanName("a\u0000b")).toBe("ab");
        expect(new TextEncoder().encode(cleanName("é".repeat(40))).length).toBe(64);
    });
});

describe("phoneNameFromUserAgent", () => {
    it("reads the model", () => {
        expect(
            phoneNameFromUserAgent(
                "Mozilla/5.0 (Linux; Android 14; Pixel 7 Build/UQ1A.240205.004; wv) AppleWebKit/537.36",
            ),
        ).toBe("Pixel 7");
        expect(phoneNameFromUserAgent("Mozilla/5.0 (Linux; Android 13; SM-S911B) AppleWebKit/537.36")).toBe(
            "SM-S911B",
        );
    });

    it("falls back when the model is hidden or missing", () => {
        expect(phoneNameFromUserAgent("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36")).toBe(
            "Android phone",
        );
        expect(phoneNameFromUserAgent("Mozilla/5.0 (X11; Linux x86_64)")).toBe("Remote Cursor phone");
    });
});
