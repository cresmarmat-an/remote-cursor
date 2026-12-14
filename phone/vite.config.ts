import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

/*
    Tauri expects this fixed port in phone/src-tauri/tauri.conf.json (devUrl).
    TAURI_DEV_HOST is set by the Tauri CLI when developing on a real phone, so the phone
    can reach the dev server over the local network.
*/
const DEV_SERVER_PORT = 1440;
const HMR_PORT = 1441;
const devHost = process.env["TAURI_DEV_HOST"];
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
        host: devHost ?? false,
        hmr: devHost ? { protocol: "ws", host: devHost, port: HMR_PORT } : true,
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
