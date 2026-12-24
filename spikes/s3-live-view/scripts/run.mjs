// Runs the built page in the installed Edge, WebView2's engine, as the app's window would hold
// it: on the origin http://tauri.localhost, with tauri.conf.json's CSP word for word, and with
// `Object.prototype` frozen before any script, as Tauri's freeze_prototype.js does. No server:
// every request is answered inside the browser's routing, the page's from target/s3/page, and
// http://ipc.localhost, Tauri's own channel, with raw bytes.
//
//   node scripts/run.mjs probes
//   node scripts/run.mjs scene <recording> [greedy] [seconds]
//   node scripts/run.mjs jar
//   node scripts/run.mjs jsm (after `build.mjs jsm.html`)
// S3_GPU=low, =software: the PC's weaker graphics chip, or none.
//
// Everything it reads and writes is under the worktree's gitignored target/s3/.
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { crc32, deflateSync } from "node:zlib";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
const kept = path.join(root, "target/s3");
const desktop = createRequire(path.join(root, "apps/desktop/package.json"));
const { chromium } = desktop("@playwright/test");
const { csp } = JSON.parse(
  readFileSync(path.join(root, "apps/desktop/src-tauri/tauri.conf.json"), "utf8"),
).app.security;

const FILES = {
  // S3_PACK=flat: with no jar (textures/src/flat.rs).
  pack: `${process.env.S3_PACK ?? "pack"}/pack.json`,
  layers: `${process.env.S3_PACK ?? "pack"}/layers.rgba`,
  jar: "jar/client-26.4.1.jar",
};
const GPU = {
  low: ["--use-angle=d3d11", "--ignore-gpu-blocklist", "--force_low_power_gpu"],
  software: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
}[process.env.S3_GPU] ?? ["--use-angle=d3d11", "--ignore-gpu-blocklist", "--enable-gpu"];
const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".png": "image/png",
};

/** A PNG of one red pixel. */
function red() {
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const out = Buffer.alloc(8 + body.length);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    out.writeUInt32BE(crc32(body), 4 + body.length);
    return out;
  };
  const head = Buffer.from([0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0]);
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", head),
    chunk("IDAT", deflateSync(Buffer.from([0, 255, 0, 0, 255]))),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const [mode = "probes", ...rest] = process.argv.slice(2);
const headed = rest.includes("headed");
const browser = await chromium.launch({
  channel: "msedge",
  headless: !headed,
  args: ["--js-flags=--expose-gc", "--enable-precise-memory-info", ...GPU],
});
const context = await browser.newContext({ viewport: { width: 1200, height: 800 } });
await context.addInitScript(() => {
  globalThis.blocked = [];
  addEventListener("securitypolicyviolation", (event) => {
    globalThis.blocked.push(`${event.effectiveDirective} ${event.blockedURI.slice(0, 40)}`);
  });
  Object.freeze(Object.prototype);
});
const page = await context.newPage();
page.on("console", (message) => {
  if (message.type() === "error" || message.type() === "warning") {
    console.log(`  console ${message.type()}: ${message.text().slice(0, 220)}`);
  }
});
page.on("pageerror", (error) => console.log(`  uncaught: ${error.message}`));
await context.route("**/*", async (route) => {
  const url = new URL(route.request().url());
  if (url.origin === "http://ipc.localhost") {
    const name = url.pathname.slice(1);
    const file = FILES[name] ?? `rec/${name}.rec`;
    await route.fulfill({
      body: readFileSync(path.join(kept, file)),
      headers: { "access-control-allow-origin": "*", "content-type": "application/octet-stream" },
    });
    return;
  }
  if (url.pathname === "/red.png") {
    await route.fulfill({ body: red(), contentType: "image/png" });
    return;
  }
  const file = path.join(kept, "page", url.pathname === "/" ? "index.html" : url.pathname);
  if (url.origin !== "http://tauri.localhost" || !existsSync(file)) {
    await route.fulfill({ status: 404, body: "" });
    return;
  }
  await route.fulfill({
    body: readFileSync(file),
    headers: {
      "content-type": TYPES[path.extname(file)] ?? "application/octet-stream",
      "content-security-policy": csp,
    },
  });
});

console.log(`Edge ${browser.version()}, CSP: ${csp}`);
if (mode === "jsm") {
  await page.goto("http://tauri.localhost/jsm.html");
  await page.waitForFunction(() => globalThis.jsm !== undefined, undefined, { timeout: 120_000 });
  console.log(await page.evaluate(() => globalThis.jsm));
} else {
  await page.goto("http://tauri.localhost/");
  await page.waitForFunction(() => globalThis.s3 !== undefined);
  if (mode === "jar") {
    console.log(await page.evaluate(() => globalThis.s3.readJar()));
  } else if (mode === "probes") {
    for (const [name, said] of Object.entries(await page.evaluate(() => globalThis.s3.probes()))) {
      console.log(`${name}: ${said}`);
    }
  } else {
    const [record = "synthetic", ...options] = rest;
    const greedy = options.includes("greedy");
    const seconds = Number(options.find((option) => /^\d+$/.test(option)) ?? 10);
    console.log(`--- ${record}, ${greedy ? "greedy" : "face by face"}`);
    console.log(
      JSON.stringify(
        await page.evaluate((a) => globalThis.s3.scene(...a), [record, greedy]),
        null,
        1,
      ),
    );
    mkdirSync(path.join(kept, "shots"), { recursive: true });
    await page.evaluate(() => {
      globalThis.s3.look(0.12);
    });
    await page.screenshot({
      path: path.join(
        kept,
        "shots",
        `${record}${greedy ? "-greedy" : ""}${process.env.S3_PACK ?? ""}.png`,
      ),
    });
    console.log(
      `ms a frame, one after the other: ${await page.evaluate(() => globalThis.s3.flood(300))}`,
    );
    console.log(
      JSON.stringify(await page.evaluate((s) => globalThis.s3.play(s), seconds), null, 1),
    );
  }
}
console.log(
  `blocked by the policy: ${JSON.stringify(await page.evaluate(() => globalThis.blocked))}`,
);
await browser.close();
