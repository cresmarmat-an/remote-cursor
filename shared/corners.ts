/*
    How round the corners of keys, buttons, panels and cards are, shared by the phone and
    PC apps. Each choice scales the theme's corner sizes; Square turns them off.
*/

export type Corners = "square" | "slight" | "medium" | "round";
export const CORNERS: readonly Corners[] = ["square", "slight", "medium", "round"];
export const DEFAULT_CORNERS: Corners = "slight";

export const CORNER_LABELS: Record<Corners, string> = {
    square: "Square",
    slight: "Slight",
    medium: "Medium",
    round: "Round",
};

// Round is the look the apps had before 0.1.4.
const CORNER_SCALE: Record<Corners, number> = {
    square: 0,
    slight: 0.4,
    medium: 0.7,
    round: 1,
};

export function parseCorners(value: unknown): Corners {
    return CORNERS.find((option) => option === value) ?? DEFAULT_CORNERS;
}

export function cornerScale(corners: Corners): number {
    return CORNER_SCALE[corners];
}

// Sets the scale the theme reads, so every themed corner follows at once.
export function applyCorners(corners: Corners, root: HTMLElement): void {
    root.style.setProperty("--corner-scale", String(cornerScale(corners)));
}
