import { describe, expect, it } from "vitest";
import { lastUsedLabel } from "./time";

describe("lastUsedLabel", () => {
    it("picks a sensible unit", () => {
        expect(lastUsedLabel(100, 150)).toBe("Used just now");
        expect(lastUsedLabel(0, 600)).toBe("Used 10 minutes ago");
        expect(lastUsedLabel(0, 3600)).toBe("Used 1 hour ago");
        expect(lastUsedLabel(0, 3 * 86_400)).toBe("Used 3 days ago");
        expect(lastUsedLabel(500, 100)).toBe("Used just now");
    });
});
