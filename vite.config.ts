import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { host: "127.0.0.1", port: 1430, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  // Lubuntu's web view can be older than the one in Windows.
  build: { target: ["chrome111", "safari16.4"] },
  test: { environment: "jsdom", dir: "src" },
});
