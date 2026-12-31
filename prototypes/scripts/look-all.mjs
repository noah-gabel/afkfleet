// The short check of every topic (T-10): each opens once in both window sizes without an error on the page,
// and a picture of it goes into target/shots/look-all/.
//   node scripts/look-all.mjs [mine]
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { app, chromium, FILE, load, MINE } from "./edge.mjs";

const file = process.argv.includes("mine") ? MINE : FILE;
const out = join(import.meta.dirname, "../target/shots/look-all");
mkdirSync(out, { recursive: true });

const OPENS = [
  ["d1", {}],
  ["d3", {}],
  ["d2-look", { topic: "d3", lab: "open" }],
  ["d4", {}],
  ["d4-chat", { topic: "d4", room: "chat" }],
  ["d5", {}],
  ["d5-chat", { topic: "d5", room: "chat" }],
  ["d6", {}],
  ["d7-b", { topic: "d7", o: "b" }],
  ["d7-c", { topic: "d7", o: "c" }],
  ["d7-bedrock", { topic: "d7", o: "b", view: "edition:bedrock" }],
  ["d8-a", { topic: "d8", o: "a" }],
  ["d8-c", { topic: "d8", o: "c" }],
  ["d9", {}],
];

const browser = await chromium.launch({ channel: "msedge" });
const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
let errors = [];
page.on("pageerror", (error) => errors.push(error.message));
const problems = [];
try {
  for (const [name, choices] of OPENS) {
    for (const w of ["800", "1100"]) {
      errors = [];
      try {
        await load(page, file, { topic: name, ...choices, w });
        await page.waitForTimeout(1_200);
        const words = (await app(page).innerText()).trim().length;
        if (words < 40) {
          throw new Error(`the window is nearly empty (${words} characters)`);
        }
        if (errors.length > 0) {
          throw new Error(`an error on the page: ${errors[0]}`);
        }
        await app(page).screenshot({ path: join(out, `${name}-${w}.png`) });
        console.log(`ok     ${name} at ${w}`);
      } catch (error) {
        const said = String(error.message).split("\n")[0];
        problems.push(`${name} at ${w}: ${said}`);
        console.log(`FAILED ${name} at ${w}: ${said}`);
      }
    }
  }
} finally {
  await browser.close();
}
console.log(problems.length === 0 ? "\nNothing failed." : `\n${problems.length} failed.`);
process.exit(problems.length === 0 ? 0 : 1);
