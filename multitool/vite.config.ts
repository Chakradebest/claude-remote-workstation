import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Three files with fixed names, which the program carries inside itself.
export default defineConfig({
  root: "multitool/ui",
  plugins: [react()],
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "firefox128",
    modulePreload: false,
    rollupOptions: { output: { entryFileNames: "app.js", assetFileNames: "app.[ext]", codeSplitting: false } },
  },
});
