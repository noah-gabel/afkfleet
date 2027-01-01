// The new interface's dev server (ADR-0083): next/index.html in place of the app's own page, at the
// address tauri.conf.json's `devUrl` names. `just dev-app next` alone starts it, through
// next/tauri.next.conf.json. Nothing builds it: what ships is vite.config.ts's.
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  root: "next",
  plugins: [react(), tailwindcss()],
  // Nothing inlined as `data:`: the CSP refuses a font that way (ADR-0020, S111).
  build: { assetsInlineLimit: 0 },
  // Keep the Tauri CLI's output visible.
  clearScreen: false,
  server: {
    // Must match `build.devUrl` in src-tauri/tauri.conf.json; fail instead of moving.
    port: 1420,
    strictPort: true,
  },
});
