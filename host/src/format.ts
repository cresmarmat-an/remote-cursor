// Pure helpers for the PC window, kept apart from the DOM so they can be tested.

const SECONDS_PER_MINUTE = 60;
const SECONDS_PER_HOUR = 3600;
const SECONDS_PER_DAY = 86_400;
const CODE_GROUP = 3;

// "482913" reads more easily as "482 913".
export function formatPairingCode(code: string): string {
    if (code.length <= CODE_GROUP) {
        return code;
    }
    return `${code.slice(0, CODE_GROUP)} ${code.slice(CODE_GROUP)}`;
}

// How long ago a Unix time was, in a few words. Future times read as "just now".
export function timeAgo(thenSeconds: number, nowSeconds: number): string {
    const elapsed = Math.max(0, Math.floor(nowSeconds - thenSeconds));
    if (elapsed < SECONDS_PER_MINUTE) {
        return "just now";
    }
    if (elapsed < SECONDS_PER_HOUR) {
        return plural(Math.floor(elapsed / SECONDS_PER_MINUTE), "minute");
    }
    if (elapsed < SECONDS_PER_DAY) {
        return plural(Math.floor(elapsed / SECONDS_PER_HOUR), "hour");
    }
    return plural(Math.floor(elapsed / SECONDS_PER_DAY), "day");
}

function plural(count: number, unit: string): string {
    return `${count} ${unit}${count === 1 ? "" : "s"} ago`;
}

// Addresses to type on the phone when it cannot find the PC by itself.
export function manualAddresses(addresses: readonly string[], port: number | null): string[] {
    if (port === null) {
        return [];
    }
    return addresses.map((address) => `${address}:${port}`);
}
