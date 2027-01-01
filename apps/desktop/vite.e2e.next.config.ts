// The new interface's e2e build (ADR-0083): e2e/next/index.html into dist-e2e-next/, as
// vite.e2e.config.ts builds today's into dist-e2e/. Its specs' pages are answered from that folder
// the same way, with the same CSP (e2e/fixtures.ts), so this file has no `preview` either.
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  root: "e2e/next",
  plugins: [react(), tailwindcss()],
  build: {
    outDir: "../../dist-e2e-next",
    emptyOutDir: true,
    // Nothing inlined as `data:`: the CSP refuses a font that way (ADR-0020, S111).
    assetsInlineLimit: 0,
  },
});
