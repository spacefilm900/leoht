// Vite builds the web view's files into dist/ (Tauri's frontendDist); Vitest runs the tests in a
// simulated browser (jsdom). The dev server port matches tauri.conf.json's devUrl.
import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { target: "safari17", outDir: "dist", sourcemap: false },
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: ["./src/test-setup.ts"],
  },
});
