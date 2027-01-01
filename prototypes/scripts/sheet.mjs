// Puts pictures of target/shots/<folder> beside each other on one: `node scripts/sheet.mjs <folder> <out> <name>…`.
import { readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { chromium } from "./edge.mjs";

const [folder = "walk", to = "sheet", ...names] = process.argv.slice(2);
const at = join(dirname(fileURLToPath(import.meta.url)), "../target/shots", folder);
const all = readdirSync(at).filter((one) => one.endsWith(".png") && !one.startsWith("sheet"));
const taken = names.length === 0 ? all : names.map((one) => `${one}.png`);
const html = `<body style="margin:8px;background:#777;font:14px sans-serif;display:grid;grid-template-columns:1fr 1fr;gap:8px">${taken
  .map(
    (one) =>
      `<div><b>${one}</b><br><img style="width:100%" src="${pathToFileURL(join(at, one)).href}"></div>`,
  )
  .join("")}</body>`;
writeFileSync(join(at, `${to}.html`), html);
const browser = await chromium.launch({ channel: "msedge" });
const page = await browser.newPage({ viewport: { width: 1640, height: 600 } });
await page.goto(pathToFileURL(join(at, `${to}.html`)).href);
await page.screenshot({ path: join(at, `${to}.png`), fullPage: true });
await browser.close();
