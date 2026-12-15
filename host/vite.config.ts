import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Tauri expects this fixed port in host/src-tauri/tauri.conf.json (devUrl).
const DEV_SERVER_PORT = 1430;
const packageJson = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")) as {
    version: string;
};

export default defineConfig({
    root: fileURLToPath(new URL(".", import.meta.url)),
    clearScreen: false,
    define: {
        __APP_VERSION__: JSON.stringify(packageJson.version),
    },
    server: {
        port: DEV_SERVER_PORT,
        strictPort: true,
        fs: { allow: [fileURLToPath(new URL("..", import.meta.url))] },
        watch: { ignored: ["**/src-tauri/**"] },
    },
    build: {
        outDir: "dist",
        emptyOutDir: true,
        target: "es2022",
        sourcemap: false,
    },
});
