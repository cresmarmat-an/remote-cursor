import { describe, expect, it } from "vitest";
import { afterCheck, afterInstallStart, errorMessage, pendingUpdate } from "./updates";

const update = { version: "0.1.2", releasePage: "https://github.com/cresmarmat-an/remote-cursor/releases/tag/v0.1.2" };

describe("update status", () => {
    it("reads a check", () => {
        expect(afterCheck(null)).toEqual({ kind: "upToDate" });
        expect(afterCheck(update)).toEqual({ kind: "available", update });
    });

    it("reads how the installer started", () => {
        expect(afterInstallStart(update, "started").kind).toBe("installerOpen");
        expect(afterInstallStart(update, "needsPermission").kind).toBe("needsPermission");
        const unsupported = afterInstallStart(update, "unsupported");
        expect(unsupported.kind).toBe("installFailed");
        expect(pendingUpdate(unsupported)).toEqual(update);
    });

    it("only offers an update that is still open", () => {
        expect(pendingUpdate({ kind: "available", update })).toEqual(update);
        expect(pendingUpdate({ kind: "dismissed", update })).toBeNull();
        expect(pendingUpdate({ kind: "upToDate" })).toBeNull();
        expect(pendingUpdate({ kind: "checkFailed", message: "offline" })).toBeNull();
    });

    it("turns rejections into readable messages", () => {
        expect(errorMessage("No network", "fallback")).toBe("No network");
        expect(errorMessage(new Error("boom"), "fallback")).toBe("boom");
        expect(errorMessage("  ", "fallback")).toBe("fallback");
        expect(errorMessage({ code: 1 }, "fallback")).toBe("fallback");
    });
});
