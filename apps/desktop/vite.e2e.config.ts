// The e2e build (Plan.md P8.9, ADR-0017): e2e/index.html, the desktop app's UI over
// fetchInvoke, into dist-e2e/, never the app's own dist/. Playwright's contexts answer the
// specs' pages from that folder themselves (e2e/fixtures.ts), with the release CSP of
// src-tauri/tauri.conf.json, only `connect-src` changed to `'self'` for fetchInvoke
// (e2e/csp.ts): nothing serves it, so this file has no `preview`.
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  root: "e2e",
  plugins: [react(), tailwindcss()],
  build: {
    outDir: "../dist-e2e",
    emptyOutDir: true,
    // Nothing inlined as `data:`: the CSP refuses a font that way (ADR-0020, S111).
    assetsInlineLimit: 0,
  },
});
