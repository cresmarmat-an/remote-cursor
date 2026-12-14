import { describe, expect, it } from "vitest";
import { formatPairingCode, manualAddresses, timeAgo } from "./format";

describe("formatPairingCode", () => {
    it("splits six digits into two groups", () => {
        expect(formatPairingCode("482913")).toBe("482 913");
    });

    it("leaves short codes alone", () => {
        expect(formatPairingCode("")).toBe("");
        expect(formatPairingCode("123")).toBe("123");
    });
});

describe("timeAgo", () => {
    it("rounds to the largest whole unit", () => {
        expect(timeAgo(1000, 1000)).toBe("just now");
        expect(timeAgo(1000, 1059)).toBe("just now");
        expect(timeAgo(1000, 1060)).toBe("1 minute ago");
        expect(timeAgo(1000, 1000 + 2 * 3600 + 5)).toBe("2 hours ago");
        expect(timeAgo(0, 3 * 86_400)).toBe("3 days ago");
    });

    it("treats future times as now", () => {
        expect(timeAgo(2000, 1000)).toBe("just now");
    });
});

describe("manualAddresses", () => {
    it("adds the port to each address", () => {
        expect(manualAddresses(["192.168.1.20"], 47824)).toEqual(["192.168.1.20:47824"]);
    });

    it("is empty until the port is known", () => {
        expect(manualAddresses(["192.168.1.20"], null)).toEqual([]);
        expect(manualAddresses([], 47824)).toEqual([]);
    });
});
