import { describe, expect, it } from "vitest";
import { defaultCustomLayout } from "./layout";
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
            multiTouch: false,
            showKeypads: false,
            orientation: "portrait",
            inputMode: "mouse",
            layoutPreset: "mirrored",
            customLayout: "broken",
            vibrate: 0,
            corners: "square",
        });
        expect(parseSettings(saved, defaults)).toEqual({
            phoneName: "My phone",
            pointerSpeed: 2.5,
            scrollSpeed: 1,
            naturalScrolling: false,
            tapToClick: true,
            multiTouch: false,
            showKeypads: false,
            orientation: "portrait",
            inputMode: "mouse",
            layoutPreset: "mirrored",
            customLayout: defaultCustomLayout(),
            vibrate: true,
            corners: "square",
        });
    });

    it("uses slight corners unless a known choice was saved", () => {
        expect(defaults.corners).toBe("slight");
        for (const corners of ["sharp", "", null, 3, "Round"]) {
            expect(parseSettings(JSON.stringify({ corners }), defaults).corners).toBe("slight");
        }
        expect(parseSettings(JSON.stringify({ corners: "round" }), defaults).corners).toBe("round");
    });

    it("turns multi-touch on and lets the screen turn by default", () => {
        expect(defaults.multiTouch).toBe(true);
        expect(defaults.orientation).toBe("auto");
    });

    it("refuses unknown orientations", () => {
        for (const orientation of ["sideways", "", null, 1, "Landscape"]) {
            expect(parseSettings(JSON.stringify({ orientation }), defaults).orientation).toBe("auto");
        }
        expect(parseSettings(JSON.stringify({ orientation: "landscape" }), defaults).orientation).toBe("landscape");
    });

    it("shows keyboard and mouse unless a known input mode was saved", () => {
        expect(defaults.inputMode).toBe("both");
        for (const inputMode of ["trackpad", "", null, 2, "Keyboard"]) {
            expect(parseSettings(JSON.stringify({ inputMode }), defaults).inputMode).toBe("both");
        }
        expect(parseSettings(JSON.stringify({ inputMode: "keyboard" }), defaults).inputMode).toBe("keyboard");
    });

    it("uses the standard layout and vibration unless something else was saved", () => {
        expect(defaults.layoutPreset).toBe("standard");
        expect(defaults.vibrate).toBe(true);
        const saved = JSON.stringify({ layoutPreset: "custom", customLayout: { portrait: { stripSide: "right" } } });
        const parsed = parseSettings(saved, defaults);
        expect(parsed.layoutPreset).toBe("custom");
        expect(parsed.customLayout.portrait.stripSide).toBe("right");
        expect(parsed.customLayout.landscape).toEqual(defaultCustomLayout().landscape);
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
