import { describe, expect, it } from "vitest";
import { mainBlock, navigationBlock, numberPadBlock, type Block } from "./keyboard-layout";

// Every grid cell a cap covers, as "column,row".
function cells(block: Block): string[] {
    const covered: string[] = [];
    for (const placed of block.caps) {
        for (let column = placed.column; column < placed.column + placed.columns; column++) {
            for (let row = placed.row; row < placed.row + placed.rows; row++) {
                covered.push(`${column},${row}`);
            }
        }
    }
    return covered;
}

function expectInsideWithoutOverlap(block: Block): void {
    const covered = cells(block);
    expect(new Set(covered).size).toBe(covered.length);
    for (const placed of block.caps) {
        expect(Number.isInteger(placed.column)).toBe(true);
        expect(Number.isInteger(placed.columns)).toBe(true);
        expect(placed.column).toBeGreaterThanOrEqual(1);
        expect(placed.column + placed.columns - 1).toBeLessThanOrEqual(block.columns);
        expect(placed.row + placed.rows - 1).toBeLessThanOrEqual(block.rows);
    }
}

describe("keyboard layout", () => {
    it("fills every main row edge to edge without overlap", () => {
        const block = mainBlock();
        expectInsideWithoutOverlap(block);
        for (let row = 1; row <= block.rows; row++) {
            const last = Math.max(
                ...block.caps.filter((placed) => placed.row === row).map((placed) => placed.column + placed.columns - 1),
            );
            expect(last).toBe(block.columns);
        }
    });

    it("keeps the side blocks inside their grids", () => {
        expectInsideWithoutOverlap(navigationBlock());
        expectInsideWithoutOverlap(numberPadBlock());
    });

    it("shows shifted characters only where they differ", () => {
        const caps = mainBlock().caps.map((placed) => placed.cap);
        expect(caps.find((cap) => cap.label === "1")?.shifted).toBe("!");
        expect(caps.find((cap) => cap.label === "Q")?.shifted).toBeUndefined();
        expect(caps.find((cap) => cap.label === ";")?.shifted).toBe(":");
    });

    it("gives the first function keys media actions for Fn", () => {
        const f1 = mainBlock().caps.find((placed) => placed.cap.label === "F1")?.cap.action;
        expect(f1?.kind === "key" ? f1.media?.key : undefined).toBe("VolumeMute");
    });

    it("gives left and right modifiers their own keys", () => {
        const names = mainBlock()
            .caps.map((placed) => placed.cap.action)
            .flatMap((action) => (action.kind === "modifier" ? [action.name] : []));
        expect(names).toEqual(["ShiftLeft", "ShiftRight", "ControlLeft", "Meta", "AltLeft", "AltRight", "Fn", "ControlRight"]);
    });

    it("puts a light on each lock key", () => {
        const lights = [...mainBlock().caps, ...navigationBlock().caps, ...numberPadBlock().caps].flatMap((placed) =>
            placed.cap.light === undefined ? [] : [placed.cap.light],
        );
        expect(lights.sort()).toEqual(["capsLock", "numLock", "scrollLock"]);
    });
});
