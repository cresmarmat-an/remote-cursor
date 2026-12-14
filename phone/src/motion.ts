/*
    Turns finger movement into pointer and wheel units for the PC: pointer acceleration,
    scroll direction, and carrying fractions over so slow movement is not lost to rounding.
*/

// Finger speed, in CSS pixels per millisecond, below which movement is not accelerated.
const ACCELERATION_START = 0.1;
// Finger speed at which acceleration stops growing.
const ACCELERATION_CAP = 2.1;
// Extra gain per unit of speed above the start.
const ACCELERATION_SLOPE = 1.2;
// Wheel units (1/120 of a notch) per CSS pixel of finger travel at scroll speed 1.
const WHEEL_UNITS_PER_PIXEL = 4;

export function pointerGain(fingerSpeed: number, sensitivity: number): number {
    const speed = Number.isFinite(fingerSpeed) ? Math.max(0, fingerSpeed) : 0;
    const boosted = Math.min(Math.max(speed - ACCELERATION_START, 0), ACCELERATION_CAP - ACCELERATION_START);
    return sensitivity * (1 + ACCELERATION_SLOPE * boosted);
}

/*
    Converts a finger movement to wheel units. On the Windows side +dy scrolls up and +dx
    scrolls right. With natural scrolling the page follows the finger, as on a phone.
*/
export function wheelUnits(
    fingerDx: number,
    fingerDy: number,
    scrollSpeed: number,
    natural: boolean,
): { dx: number; dy: number } {
    const scale = WHEEL_UNITS_PER_PIXEL * scrollSpeed;
    const direction = natural ? 1 : -1;
    // Adding 0 turns -0 into 0.
    return {
        dx: -direction * fingerDx * scale + 0,
        dy: direction * fingerDy * scale + 0,
    };
}

// Hands out whole units and keeps the fraction for next time.
export class Carry {
    private x = 0;
    private y = 0;

    take(dx: number, dy: number): { dx: number; dy: number } {
        this.x += dx;
        this.y += dy;
        const wholeX = Math.trunc(this.x) + 0;
        const wholeY = Math.trunc(this.y) + 0;
        this.x -= wholeX;
        this.y -= wholeY;
        return { dx: wholeX, dy: wholeY };
    }

    reset(): void {
        this.x = 0;
        this.y = 0;
    }
}
