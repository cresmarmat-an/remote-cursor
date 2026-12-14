import { defineConfig } from "vitest/config";

export default defineConfig({
    test: {
        include: ["shared/**/*.test.ts", "host/src/**/*.test.ts", "phone/src/**/*.test.ts"],
        environment: "node",
    },
});
