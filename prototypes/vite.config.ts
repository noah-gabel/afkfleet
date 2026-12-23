// The prototype's Vite config. Unlike the app's (ADR-0020, S111), it inlines every asset as `data:`:
// the prototype ships as one HTML file that opens from the disk, and has no CSP of the app's.
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  // Relative, so the build's page would also work from any folder.
  base: "./",
  plugins: [react(), tailwindcss()],
  server: {
    port: 5190,
    strictPort: true,
  },
  build: {
    outDir: "target/dist",
    emptyOutDir: true,
    assetsInlineLimit: Number.MAX_SAFE_INTEGER,
    cssCodeSplit: false,
    // The polyfill fetches; one chunk has nothing to preload.
    modulePreload: { polyfill: false },
  },
});
