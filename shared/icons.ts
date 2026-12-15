/*
    Line icons for both apps, drawn as SVG paths on a 24 by 24 grid. They use
    currentColor, so they follow the button's text color in every theme.
*/

const SVG_NS = "http://www.w3.org/2000/svg";

const MOUSE_BODY = "M8 3h8a4 4 0 0 1 4 4v8a8 8 0 0 1-16 0V7a4 4 0 0 1 4-4Z";
const MOUSE_SPLIT = "M4 10.5h16M12 3v7.5";

// Outlines, drawn with the stroke.
const PATHS = {
    settings: [
        "M12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Z",
        "M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.6 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.6-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1Z",
    ],
    keyboard: ["M2 6h20v12H2z", "M6 10h.01", "M10 10h.01", "M14 10h.01", "M18 10h.01", "M7 14h10"],
    keyboardAndMouse: ["M2 6h11v9H2z", "M5 10h5", "M18 8h1a2.5 2.5 0 0 1 2.5 2.5v4a3.5 3.5 0 0 1-7 0v-4A2.5 2.5 0 0 1 17 8Z"],
    keypads: ["M3 6h11v12H3z", "M17 6h4v12h-4z", "M6 10h5", "M6 14h5"],
    phoneKeyboard: ["M3 7h18v10H3z", "M7 11h.01", "M11 11h.01", "M15 11h.01", "M8 14h8"],
    disconnect: ["M12 3v8", "M7.5 6.5a7 7 0 1 0 9 0"],
    up: ["M7 14l5-5 5 5"],
    down: ["M7 10l5 5 5-5"],
    mouse: ["M8 4h8a3 3 0 0 1 3 3v8a7 7 0 0 1-14 0V7a3 3 0 0 1 3-3Z", "M12 4v6"],
    mouseLeft: [MOUSE_BODY, MOUSE_SPLIT],
    mouseRight: [MOUSE_BODY, MOUSE_SPLIT],
    mouseMiddle: [MOUSE_BODY, "M4 10.5h16"],
    layout: ["M3 4h18v16H3z", "M3 11h18", "M9 11v9"],
    swap: ["M7 4v14", "M4 15l3 3 3-3", "M17 20V6", "M14 9l3-3 3 3"],
    close: ["M6 6l12 12", "M18 6L6 18"],
    minimize: ["M5 12h14"],
    maximize: ["M5 5h14v14H5z"],
    restore: ["M8 8h11v11H8z", "M5 16V5h11"],
} as const;

export type IconName = keyof typeof PATHS;

// Solid areas drawn under the outlines, such as the pressed button of a mouse.
const FILLS: Partial<Record<IconName, readonly string[]>> = {
    mouseLeft: ["M12 3H8a4 4 0 0 0-4 4v3.5h8Z"],
    mouseRight: ["M12 3h4a4 4 0 0 1 4 4v3.5h-8Z"],
    mouseMiddle: ["M10.5 5.5a1.5 1.5 0 0 1 3 0v2.5a1.5 1.5 0 0 1-3 0Z"],
};

export function icon(name: IconName): SVGSVGElement {
    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    svg.classList.add("icon");
    for (const d of FILLS[name] ?? []) {
        const fill = document.createElementNS(SVG_NS, "path");
        fill.setAttribute("d", d);
        fill.classList.add("icon-fill");
        svg.append(fill);
    }
    for (const d of PATHS[name]) {
        const path = document.createElementNS(SVG_NS, "path");
        path.setAttribute("d", d);
        svg.append(path);
    }
    return svg;
}
