const SECONDS_PER_MINUTE = 60;
const SECONDS_PER_HOUR = 3600;
const SECONDS_PER_DAY = 86_400;

// When a PC was last used, in a few words.
export function lastUsedLabel(thenSeconds: number, nowSeconds: number): string {
    const elapsed = Math.max(0, Math.floor(nowSeconds - thenSeconds));
    if (elapsed < SECONDS_PER_HOUR) {
        return elapsed < 2 * SECONDS_PER_MINUTE ? "Used just now" : `Used ${Math.floor(elapsed / SECONDS_PER_MINUTE)} minutes ago`;
    }
    if (elapsed < SECONDS_PER_DAY) {
        const hours = Math.floor(elapsed / SECONDS_PER_HOUR);
        return `Used ${hours} hour${hours === 1 ? "" : "s"} ago`;
    }
    const days = Math.floor(elapsed / SECONDS_PER_DAY);
    return `Used ${days} day${days === 1 ? "" : "s"} ago`;
}
