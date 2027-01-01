// Goes through the app step by step and takes pictures on the way: `node scripts/walk.mjs "who=user&w=1100" <step>…`.
// A step is `n:name` or `n:name::2` (a part's name, and which of them), `b:words` (a button in front), `l:words` (the last such one), `o:words` (outside
// the app), `m:words` ("Make it happen"), `t:text`, `k:Key`, `w:ms`, `h:data=failed` (another choice in the address) or `s:name` (a picture into target/shots/walk).
// At the end it says what can be pressed. `FILE=friends` takes the friends' file.
import { mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { app, buttonOf, chromium, FILE, load, MINE, named } from "./edge.mjs";

const [choices, ...steps] = process.argv.slice(2);
const given = Object.fromEntries(new URLSearchParams(choices));
const out = join(dirname(fileURLToPath(import.meta.url)), "../target/shots/walk");
mkdirSync(out, { recursive: true });
const size = { 800: [1000, 860], 1100: [1300, 940], fill: [2560, 1440] }[given.w ?? "1100"];
const browser = await chromium.launch({ channel: "msedge" });
const page = await browser.newPage({ viewport: { width: size[0], height: size[1] } });
page.on("pageerror", (error) => console.log(`ERROR ${error.message}`));
await load(page, process.env.FILE === "friends" ? FILE : MINE, given);
await page.waitForTimeout(500);
for (const step of steps) {
  const [is, what, nth = "0"] = [step[0], ...step.slice(2).split("::")];
  const quick = { timeout: 4_000 };
  try {
    if (is === "n") await named(page, what).nth(Number(nth)).click(quick);
    else if (is === "b") await (await buttonOf(page, what)).click(quick);
    else if (is === "o")
      await page
        .locator('[data-slot="outside"]')
        .getByRole("button", { name: what })
        .first()
        .click(quick);
    else if (is === "m") {
      await page.locator('[data-slot="make-it-happen"] > button').click(quick);
      await page
        .locator('[data-slot="make-it-happen"]')
        .getByRole("button", { name: what })
        .first()
        .click(quick);
    } else if (is === "l")
      await app(page)
        .getByRole("button", { name: what })
        .filter({ visible: true })
        .last()
        .click(quick);
    else if (is === "t") await page.keyboard.type(what);
    else if (is === "h")
      await page.evaluate((more) => {
        const all = new URLSearchParams(location.hash.slice(1));
        for (const [key, value] of new URLSearchParams(more)) all.set(key, value);
        location.hash = all.toString();
      }, what);
    else if (is === "k") await page.keyboard.press(what);
    else if (is === "w") await page.waitForTimeout(Number(what));
    else if (is === "s") await app(page).screenshot({ path: join(out, `${what}.png`) });
    await page.waitForTimeout(350);
  } catch (error) {
    console.log(`STOPPED at ${step}: ${error.message.split("\n")[0]}`);
    await app(page).screenshot({ path: join(out, "stopped.png") });
    break;
  }
}
const seen = await app(page).evaluate((root) =>
  [...root.querySelectorAll("button, input, select, [role=tab]")]
    .filter(
      (one) =>
        one.getClientRects().length > 0 &&
        one.closest("[inert]") === null &&
        one.closest('[data-name="column"]') === null,
    )
    .map(
      (one) =>
        `${one.dataset.name ?? ""}|${(one.getAttribute("aria-label") ?? one.textContent ?? "").trim().slice(0, 50)}`,
    ),
);
console.log(seen.join("\n"));
const outside = await page.locator('[data-slot="outside"]').innerText();
console.log(`OUTSIDE ${outside.replaceAll("\n", " | ")}`);
await browser.close();
