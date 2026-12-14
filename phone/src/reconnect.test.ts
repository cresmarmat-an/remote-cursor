import { describe, expect, it } from "vitest";
import { retryDelay, RETRY_DELAYS_MS } from "./reconnect";

describe("retryDelay", () => {
    it("waits longer each time and then stops", () => {
        expect(retryDelay(0)).toBe(300);
        expect(retryDelay(RETRY_DELAYS_MS.length - 1)).toBe(5000);
        expect(retryDelay(RETRY_DELAYS_MS.length)).toBeNull();
    });
});
