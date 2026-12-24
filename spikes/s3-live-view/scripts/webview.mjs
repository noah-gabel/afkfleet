// The same page in the real app: starts target/app-check/afkfleet-check.exe (`just
// app-build-check`, the one app file a session may start) with WebView2's DevTools port on
// 127.0.0.1, and evaluates the spike's bundle in the app's own window. The policy, the frozen
// prototype and the engine are the app's; only the script comes in through DevTools, which the
// policy doesn't judge. What that script then does, it judges.
//
//   S3_FORMAT=iife node scripts/build.mjs && node scripts/webview.mjs [recording] [greedy] [seconds]
import { spawn } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
const kept = path.join(root, "target/s3");
const { chromium } = createRequire(path.join(root, "apps/desktop/package.json"))(
  "@playwright/test",
);
const PORT = 9333;

const [record = "synthetic", ...options] = process.argv.slice(2);
const greedy = options.includes("greedy");
const seconds = Number(options.find((option) => /^\d+$/.test(option)) ?? 10);

const app = spawn(path.join(root, "target/app-check/afkfleet-check.exe"), [], {
  env: {
    ...process.env,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} --js-flags=--expose-gc --enable-precise-memory-info`,
  },
  stdio: "ignore",
});
try {
  let browser;
  for (let attempt = 0; browser === undefined; attempt += 1) {
    try {
      browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
    } catch (error) {
      if (attempt > 40) throw error;
      await new Promise((next) => setTimeout(next, 500));
    }
  }
  const page = browser.contexts()[0]?.pages()[0];
  if (page === undefined) throw new Error("the app shows no page");
  await page.waitForLoadState("load");
  page.on("console", (message) => {
    if (message.type() === "error") console.log(`  console error: ${message.text().slice(0, 160)}`);
  });
  console.log(`WebView2 ${browser.version()}, ${page.url()}`);
  console.log(
    await page.evaluate(() => {
      globalThis.blocked = [];
      addEventListener("securitypolicyviolation", (event) => {
        globalThis.blocked.push(`${event.effectiveDirective} ${event.blockedURI.slice(0, 40)}`);
      });
      const canvas = document.createElement("canvas");
      canvas.id = "view";
      Object.assign(canvas.style, {
        position: "fixed",
        inset: "0",
        width: "100vw",
        height: "100vh",
        zIndex: "9999",
      });
      document.body.append(canvas);
      return {
        frozen: Object.isFrozen(Object.prototype),
        size: [innerWidth, innerHeight],
        ratio: devicePixelRatio,
      };
    }),
  );
  const give = async (name, file) => {
    const text = readFileSync(path.join(kept, file)).toString("base64");
    await page.evaluate(
      ([key, base64]) => {
        globalThis.s3given ??= new Map();
        globalThis.s3given.set(key, Uint8Array.from(atob(base64), (c) => c.charCodeAt(0)).buffer);
      },
      [name, text],
    );
  };
  await give("pack", "pack/pack.json");
  await give("layers", "pack/layers.rgba");
  await give(record, `rec/${record}.rec`);
  const assets = path.join(kept, "page/assets");
  const bundle = readdirSync(assets).find(
    (name) => name.startsWith("index-") && name.endsWith(".js"),
  );
  await page.evaluate(readFileSync(path.join(assets, bundle ?? ""), "utf8"));
  for (const [name, said] of Object.entries(await page.evaluate(() => globalThis.s3.probes()))) {
    console.log(`${name}: ${said}`);
  }
  console.log(`--- ${record}, ${greedy ? "greedy" : "face by face"}`);
  console.log(
    JSON.stringify(
      await page.evaluate((a) => globalThis.s3.scene(...a), [record, greedy]),
      null,
      1,
    ),
  );
  mkdirSync(path.join(kept, "shots"), { recursive: true });
  await page.evaluate(() => globalThis.s3.look(0.12));
  await page.screenshot({ path: path.join(kept, "shots", `webview-${record}.png`) });
  console.log(
    `ms a frame, one after the other: ${await page.evaluate(() => globalThis.s3.flood(300))}`,
  );
  console.log(JSON.stringify(await page.evaluate((s) => globalThis.s3.play(s), seconds), null, 1));
  console.log(
    `blocked by the policy: ${JSON.stringify(await page.evaluate(() => globalThis.blocked))}`,
  );
} finally {
  app.kill();
}
