// The spike's page, built as the app's e2e build is: nothing inlined as `data:`. Vite itself is
// the repository's (apps/desktop); run through ../scripts/build.mjs.
export default {
  root: import.meta.dirname,
  logLevel: "warn",
  build: {
    outDir: "../../../target/s3/page",
    emptyOutDir: true,
    assetsInlineLimit: 0,
    rollupOptions: {
      input: process.env.S3_ENTRY ?? `${import.meta.dirname}/index.html`,
      // One script without imports, for scripts/webview.mjs to evaluate.
      output: process.env.S3_FORMAT === "iife" ? { format: "iife" } : {},
    },
  },
  worker: { format: "es" },
  // An evaluated script has no address of its own.
  define:
    process.env.S3_FORMAT === "iife"
      ? { "import.meta.url": JSON.stringify("http://tauri.localhost/assets/") }
      : {},
};
