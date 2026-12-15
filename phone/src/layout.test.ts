import { describe, expect, it } from "vitest";
import {
    clampShare,
    clampWidth,
    defaultCustomLayout,
    KEYBOARD_SHARE_RANGE,
    LAYOUT_PRESETS,
    nextOf,
    panelLayout,
    parsePreset,
    parseScreenLayout,
    screenLayoutOf,
    standardPanel,
    STRIP_SIDES,
    TRACKPAD_WIDTH_RANGE,
    withPanel,
} from "./layout";

const custom = defaultCustomLayout();

describe("presets", () => {
    it("keep every built-in value inside the ranges the editor allows", () => {
        for (const preset of LAYOUT_PRESETS) {
            for (const facing of ["portrait", "landscape"] as const) {
                const panel = panelLayout(preset, custom, facing);
                expect(panel.keyboardShare).toBeGreaterThanOrEqual(KEYBOARD_SHARE_RANGE.min);
                expect(panel.keyboardShare).toBeLessThanOrEqual(KEYBOARD_SHARE_RANGE.max);
                expect(panel.trackpadWidth).toBeGreaterThanOrEqual(TRACKPAD_WIDTH_RANGE.min);
                expect(panel.trackpadWidth).toBeLessThanOrEqual(TRACKPAD_WIDTH_RANGE.max);
            }
        }
    });

    it("give the typing preset more keyboard and the trackpad preset less", () => {
        const standard = panelLayout("standard", custom, "landscape").keyboardShare;
        expect(panelLayout("typing", custom, "landscape").keyboardShare).toBeGreaterThan(standard);
        expect(panelLayout("trackpad", custom, "landscape").keyboardShare).toBeLessThan(standard);
    });

    it("read the saved layout for custom", () => {
        const mine = { ...custom, portrait: { ...custom.portrait, stripSide: "off" as const } };
        expect(panelLayout("custom", mine, "portrait").stripSide).toBe("off");
        expect(panelLayout("standard", mine, "portrait").stripSide).toBe("left");
    });

    it("hand out copies, so editing one never changes a preset", () => {
        const panel = panelLayout("standard", custom, "portrait");
        panel.keyboardShare = 0.7;
        expect(panelLayout("standard", custom, "portrait").keyboardShare).not.toBe(0.7);
    });
});

describe("withPanel", () => {
    it("starts from the preset on screen and changes only the way the phone is held", () => {
        const edited = withPanel("typing", custom, "landscape", (panel) => ({ ...panel, stripSide: "right" }));
        expect(edited.landscape).toEqual({ ...panelLayout("typing", custom, "landscape"), stripSide: "right" });
        expect(edited.portrait).toEqual(panelLayout("typing", custom, "portrait"));
    });

    it("puts one way back to standard with standardPanel", () => {
        const mine = screenLayoutOf("mirrored", custom);
        const reset = withPanel("custom", mine, "portrait", () => standardPanel("portrait"));
        expect(reset.portrait).toEqual(panelLayout("standard", custom, "portrait"));
        expect(reset.landscape).toEqual(mine.landscape);
    });
});

describe("parsing", () => {
    it("falls back to the standard layout for broken saves", () => {
        for (const saved of [null, undefined, 3, "x", [], {}]) {
            expect(parseScreenLayout(saved)).toEqual(defaultCustomLayout());
        }
    });

    it("keeps good values and replaces bad ones one field at a time", () => {
        const parsed = parseScreenLayout({
            portrait: { keyboardFirst: true, keyboardShare: 0.9, trackpadWidth: 0.6, stripSide: "middle", buttonsPlace: "off" },
            landscape: "wide",
        });
        expect(parsed.portrait).toEqual({
            keyboardFirst: true,
            keyboardShare: defaultCustomLayout().portrait.keyboardShare,
            trackpadWidth: 0.6,
            stripSide: "left",
            buttonsPlace: "off",
        });
        expect(parsed.landscape).toEqual(defaultCustomLayout().landscape);
    });

    it("accepts only known presets", () => {
        expect(parsePreset("typing", "standard")).toBe("typing");
        for (const saved of ["Typing", "", null, 0]) {
            expect(parsePreset(saved, "standard")).toBe("standard");
        }
    });
});

describe("helpers", () => {
    it("clamp shares and widths to their ranges", () => {
        expect(clampShare(0)).toBe(KEYBOARD_SHARE_RANGE.min);
        expect(clampShare(1)).toBe(KEYBOARD_SHARE_RANGE.max);
        expect(clampShare(0.5)).toBe(0.5);
        expect(clampWidth(0)).toBe(TRACKPAD_WIDTH_RANGE.min);
        expect(clampWidth(2)).toBe(TRACKPAD_WIDTH_RANGE.max);
    });

    it("step through options and wrap round", () => {
        expect(nextOf(STRIP_SIDES, "left")).toBe("right");
        expect(nextOf(STRIP_SIDES, "off")).toBe("left");
    });
});
