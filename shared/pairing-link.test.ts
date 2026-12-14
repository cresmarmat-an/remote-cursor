import { describe, expect, it } from "vitest";
import { buildPairingLink, parsePairingLink } from "./pairing-link";

const LINK = { hostName: "WORK-PC", addresses: ["192.168.1.20:47824", "10.0.0.5:47824"], code: "482913" };

describe("pairing link", () => {
    it("reads back what it wrote", () => {
        const text = buildPairingLink(LINK);
        expect(text).not.toBeNull();
        expect(parsePairingLink(text ?? "")).toEqual(LINK);
    });

    it("keeps names with spaces and symbols intact", () => {
        const text = buildPairingLink({ ...LINK, hostName: "Ana's PC & more" }) ?? "";
        expect(parsePairingLink(text)?.hostName).toBe("Ana's PC & more");
    });

    it("needs an address and a 6-digit code to build", () => {
        expect(buildPairingLink({ ...LINK, addresses: [] })).toBeNull();
        expect(buildPairingLink({ ...LINK, addresses: ["fe80::1"] })).toBeNull();
        expect(buildPairingLink({ ...LINK, code: "12345" })).toBeNull();
        expect(buildPairingLink({ ...LINK, code: "" })).toBeNull();
    });

    it("falls back to the first address when the name is empty", () => {
        const text = buildPairingLink({ ...LINK, hostName: " \u0007 " }) ?? "";
        expect(parsePairingLink(text)?.hostName).toBe("192.168.1.20:47824");
    });

    it("rejects text that is not a pairing link", () => {
        expect(parsePairingLink("")).toBeNull();
        expect(parsePairingLink("https://example.com/?c=482913")).toBeNull();
        expect(parsePairingLink("remotecursor://pair?v=2&a=192.168.1.20:47824&c=482913")).toBeNull();
        expect(parsePairingLink("remotecursor://pair?v=1&a=192.168.1.20:47824&c=48291")).toBeNull();
        expect(parsePairingLink("remotecursor://pair?v=1&a=192.168.1.20:47824&c=4829130")).toBeNull();
        expect(parsePairingLink("remotecursor://pair?v=1&c=482913")).toBeNull();
    });

    it("rejects bad addresses", () => {
        const bad = ["300.1.1.1:47824", "192.168.1.20", "192.168.1.20:0", "192.168.1.20:70000", "evil.example:47824"];
        for (const address of bad) {
            expect(parsePairingLink(`remotecursor://pair?v=1&a=${address}&c=482913`)).toBeNull();
        }
    });

    it("rejects oversized links", () => {
        const many = Array.from({ length: 9 }, () => "192.168.1.20:47824").join(",");
        expect(parsePairingLink(`remotecursor://pair?v=1&a=${many}&c=482913`)).toBeNull();
        expect(parsePairingLink(`remotecursor://pair?v=1&a=192.168.1.20:47824&c=482913&n=${"x".repeat(600)}`)).toBeNull();
    });

    it("shortens long names", () => {
        const text = buildPairingLink({ ...LINK, hostName: "x".repeat(100) }) ?? "";
        expect(parsePairingLink(text)?.hostName).toHaveLength(64);
    });
});
