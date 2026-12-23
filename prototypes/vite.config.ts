// The prototype's Vite config. Unlike the app's (ADR-0020, S111), it inlines every asset as `data:`:
// the prototype ships as one HTML file that opens from the disk, and has no CSP of the app's.
//
// `--mode mine` is the user's own file: Mojang's textures, fetched by scripts/mojang.mjs into the ignored
// target/mojang/, take the place of our drawings. Any other build gets none, whatever lies there.
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";

const TEXTURES = "virtual:textures";
const NONE = `\0${TEXTURES}`;

function textures(isMine: boolean): Plugin {
  return {
    name: "textures",
    resolveId(id) {
      if (id !== TEXTURES) {
        return null;
      }
      return isMine ? this.resolve("/target/mojang/textures.json") : NONE;
    },
    load: (id) => (id === NONE ? "export default null;" : null),
  };
}

export default defineConfig(({ mode }) => {
  const isMine = mode === "mine";
  return {
    // Relative, so the build's page would also work from any folder.
    base: "./",
    plugins: [textures(isMine), react(), tailwindcss()],
    server: {
      port: 5190,
      strictPort: true,
    },
    build: {
      // Two folders, so nothing of the one build can lie in the other.
      outDir: isMine ? "target/dist-mine" : "target/dist",
      emptyOutDir: true,
      assetsInlineLimit: Number.MAX_SAFE_INTEGER,
      cssCodeSplit: false,
      // The polyfill fetches; one chunk has nothing to preload.
      modulePreload: { polyfill: false },
    },
  };
});
