import { create } from "qrcode";

const SVG_NAMESPACE = "http://www.w3.org/2000/svg";
// Scanners need a light margin of four modules around the code.
const QUIET_ZONE = 4;

/*
    One SVG path for the dark modules. Runs of dark modules on a row become a
    single rectangle, which keeps the path short for the WebView to draw.
*/
export function modulePath(size: number, isDark: (row: number, column: number) => boolean): string {
    const parts: string[] = [];
    for (let row = 0; row < size; row += 1) {
        let column = 0;
        while (column < size) {
            if (!isDark(row, column)) {
                column += 1;
                continue;
            }
            const start = column;
            while (column < size && isDark(row, column)) {
                column += 1;
            }
            parts.push(`M${start + QUIET_ZONE} ${row + QUIET_ZONE}h${column - start}v1h${start - column}z`);
        }
    }
    return parts.join("");
}

// Draws text as a QR code. Colors are fixed dark on light because scanners expect that.
export function qrCode(text: string, label: string): SVGSVGElement {
    const { modules } = create(text, { errorCorrectionLevel: "M" });
    const span = modules.size + QUIET_ZONE * 2;
    const svg = document.createElementNS(SVG_NAMESPACE, "svg");
    svg.setAttribute("class", "qr");
    svg.setAttribute("viewBox", `0 0 ${span} ${span}`);
    svg.setAttribute("shape-rendering", "crispEdges");
    svg.setAttribute("role", "img");
    svg.setAttribute("aria-label", label);
    const background = document.createElementNS(SVG_NAMESPACE, "rect");
    background.setAttribute("width", String(span));
    background.setAttribute("height", String(span));
    background.setAttribute("fill", "#ffffff");
    const dark = document.createElementNS(SVG_NAMESPACE, "path");
    dark.setAttribute("d", modulePath(modules.size, (row, column) => modules.get(row, column) === 1));
    dark.setAttribute("fill", "#0b0f14");
    svg.append(background, dark);
    return svg;
}
