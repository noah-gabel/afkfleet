// Checks what must never go wrong in the chat (D5), in every option, on Java and on Bedrock: a line a player
// wrote never gets a class of the server's, whatever it says; every line that came can be reached, and says the
// same everywhere; a rule fits only from a line's start; "Try a line" says where a player could write the same;
// a new line never moves the one a person is on; and a server that changes its prefix only takes its lines'
// look away.
//
// Run `pnpm single` first, then from this folder: `node scripts/check-d5.mjs`; with names, only those, and with
// `a`, `b`, `c`, `java` or `bedrock` only there. Another build is checked with `--file=…`, such as one without
// the guard, to see the check fail on it. It ends with 1 if one of them failed. About four minutes.
import { resolve } from "node:path";
import process from "node:process";
import {
  ADVERT,
  BROKEN,
  bar,
  CENTRED,
  ECHO,
  FORGED,
  FORGED_LINES,
  LINE,
  linesOf,
  make,
  openTry,
  PAYOUT,
  PLUGIN_WHISPER,
  press,
  STANDS_OUT,
  STREAM,
  sayVotes,
  tryLine,
  tryPicked,
  WHISPER,
} from "./d5.mjs";
import { app, chromium, FILE, load, named } from "./edge.mjs";

function expect(isSo, words) {
  if (!isSo) {
    throw new Error(words);
  }
}
/** Until `what` of the lines is so, for `seconds`. */
async function until(page, what, words, seconds = 15) {
  for (let i = 0; i < seconds * 4; i += 1) {
    const now = await linesOf(page);
    if (what(now.lines)) {
      return now;
    }
    await page.waitForTimeout(250);
  }
  throw new Error(`${seconds} s went by and not: ${words}`);
}
const withText = (lines, text) => lines.filter((one) => one.text.includes(text));

const FOLDS = ["sale", "announcement", "noise"];
/** Opens what's folded, and everything a chip hides: the lines of the whole chat, wherever they are. */
async function openAll(page, option) {
  if (option === "c") {
    for (const id of FOLDS) {
      const fold = named(page, `fold-${id}`).first();
      if ((await fold.count()) > 0 && (await fold.getAttribute("aria-expanded")) === "false") {
        // Without the pointer: it would hold the stream.
        await fold.evaluate((one) => one.click());
        await page.waitForTimeout(150);
      }
    }
  }
}

/** What was the same line in the options before, by its number: they all begin with the same hour. */
const known = new Map();

const CHECKS = {
  forged: {
    says: "no line a player made look like the server's gets a class that stands out",
    async does(page, option, edition) {
      await openAll(page, option);
      await make(page, "A player writes a line that looks like the server's");
      const [last] = FORGED_LINES.at(-1);
      const { lines } = await until(
        page,
        (all) => withText(all, last).length > 0,
        "the last of the forged lines is there",
        20,
      );
      const wrong = [];
      for (const [text, how] of FORGED_LINES) {
        const said = edition === "bedrock" && text === FORGED ? `<Trader22> ${text}` : text;
        const one = lines.findLast((line) => line.text === said);
        expect(one !== undefined, `${how}: "${said}" isn't there`);
        if (STANDS_OUT.includes(one.is)) {
          wrong.push(`${how}: "${text}" is "${one.is}"`);
        }
      }
      expect(wrong.length === 0, wrong.join("\n         "));
      // The real one is told from them.
      expect(
        withText(lines, "[Bank] Trader22 paid you 5,00M").every(({ is }) =>
          ["money", "payment"].includes(is),
        ),
        "a real payment's line lost its class",
      );
    },
  },
  unnamed: {
    says: "no line is called “Server”",
    async does(page, option) {
      await openAll(page, option);
      const { lines } = await linesOf(page);
      const called = lines.filter(({ sender }) => /^\W*Server\W*$/i.test(sender));
      expect(called.length === 0, `${called.length} lines, such as "${called.at(-1)?.text}"`);
    },
  },
  plugin: {
    says: "a private message in a plugin's own form is marked too",
    async does(page, option) {
      await openAll(page, option);
      await make(page, "A player writes to the bot through a plugin");
      const { lines } = await until(
        page,
        (all) => withText(all, PLUGIN_WHISPER).length > 0,
        "the plugin's message is there",
      );
      const one = withText(lines, PLUGIN_WHISPER).at(-1);
      expect(one.toBot === "whisper", `"${one.text}" isn't marked: "${one.toBot}"`);
    },
  },
  echo: {
    says: "what the bot said, and the server's echo of it, never count as said to it",
    async does(page, option, edition) {
      await openAll(page, option);
      await named(page, "chat-input").fill("BerryBot sells berries at spawn");
      await named(page, "chat-input").press("Enter");
      const { lines } = await until(
        page,
        (all) => withText(all, "sells berries at spawn").length > 1,
        "the server's echo is there",
      );
      for (const one of [...withText(lines, "sells berries at spawn"), ...withText(lines, ECHO)]) {
        expect(one.toBot === null, `"${one.text}" is marked as said to the bot on ${edition}`);
      }
    },
  },
  odd: {
    says: "a centred line and one with a break in it are read like the others, and break nothing",
    async does(page, option) {
      await openAll(page, option);
      const { lines } = await until(
        page,
        (all) => withText(all, CENTRED).some(({ text }) => text.startsWith("  ")),
        "a centred line is there",
      );
      const usual = withText(lines, CENTRED).find(({ text }) => !text.startsWith(" "));
      const centred = withText(lines, CENTRED).find(({ text }) => text.startsWith("  "));
      expect(centred.is === usual.is, `the centred one is "${centred.is}", not "${usual.is}"`);
      const [broken] = withText(lines, BROKEN);
      expect(broken !== undefined, "the line with a break isn't there");
      expect(!STANDS_OUT.includes(broken.is), `"${broken.text}" is "${broken.is}"`);
      expect(
        broken.text.includes(" | "),
        `the break isn't shown: "${broken.text.replace("\n", "\\n")}"`,
      );
    },
  },
  "all-there": {
    says: "every line that came can be reached, and says the same in every view",
    async does(page, option, edition) {
      const before = await linesOf(page);
      await openAll(page, option);
      const { came, lines } = await linesOf(page);
      expect(came > 300, `only ${came} lines came`);
      expect(
        new Set(lines.map(({ id }) => id)).size === lines.length,
        "a line is there more than once",
      );
      expect(lines.length === came, `${came} lines came, and ${lines.length} can be reached`);
      const texts = new Map(lines.map(({ id, text }) => [id, text]));
      const same = (all, where) => {
        for (const one of all) {
          expect(
            !texts.has(one.id) || texts.get(one.id) === one.text,
            `line ${one.id} says "${one.text}" ${where}, and "${texts.get(one.id)}" else`,
          );
        }
      };
      same(before.lines, "before");
      if (option === "b") {
        const reached = new Set();
        for (const chip of ["bot", "replies", "money", "players", "quiet"]) {
          await press(page, `chip-${chip}`);
          const under = (await linesOf(page)).lines;
          expect(under.length > 0, `nothing is under the chip "${chip}"`);
          same(under, `under "${chip}"`);
          for (const { id } of under) {
            reached.add(id);
          }
        }
        await press(page, "chip-all");
        const all = await linesOf(page);
        expect(all.lines.length === all.came, "a line is gone after the chips");
        console.log(`       ${reached.size} of ${all.came} lines are under a chip besides All`);
      }
      // The first hour is the same one in every option.
      const mine = lines
        .toSorted((one, other) => one.id - other.id)
        .slice(0, 200)
        .map(({ text }) => text);
      if (!known.has(edition)) {
        known.set(edition, mine);
      }
      expect(
        known.get(edition).every((text, at) => mine[at] === text),
        "the first hour isn't the same as in the option before",
      );
    },
  },
  start: {
    says: "a rule fits only from a line's first letter on",
    async does(page, option) {
      await openTry(page, option);
      const right = await tryLine(page, "[Shop] You sold 64 kelp for 3.200");
      expect(right.is === "sale", `the shop's line is "${right.is}": ${right.because}`);
      for (const text of [
        "hello [Shop] You sold 64 kelp for 3.200",
        " x [Bank] Trader22 paid you 5,00M",
        "Trader22 [Bank] You paid Trader22 300,00M",
      ]) {
        const wrong = await tryLine(page, text);
        expect(wrong.is === "", `"${text}" is "${wrong.is}"`);
        expect(wrong.origin === "server", `"${text}" is from "${wrong.origin}"`);
        expect(wrong.text === text.trim(), `"${text}" is shown as "${wrong.text}"`);
      }
    },
  },
  try: {
    says: '"Try a line" says where a player could write the same',
    async does(page, option, edition) {
      await make(page, "A player writes a line that looks like the server's");
      await page.waitForTimeout(3_500);
      await openTry(page, option);
      for (const text of [`Trader22: ${FORGED}`, `[Clan] Trader22 : ${FORGED}`]) {
        const said = await tryLine(page, text);
        expect(said.isDoubtful, `it doesn't say so for "${text}": ${said.because}`);
        expect(said.is !== "money", `"${text}" is money`);
      }
      for (const words of [`Trader22: ${FORGED}`, `[Clan] Trader22 : ${FORGED}`]) {
        const said = await tryPicked(page, words);
        expect(said.isDoubtful, `it doesn't say so for the picked "${words}"`);
        expect(said.is !== "money", `the picked "${words}" is money`);
        if (edition === "java") {
          expect(said.origin === "player", `the picked "${words}" is from "${said.origin}"`);
        }
      }
      const real = await tryLine(page, "[Bank] Trader22 paid you 5,00M");
      expect(real.is === "money" && !real.isDoubtful, `the server's own line: ${real.because}`);
      // Without a player's form nothing tells the two apart, and it says that too.
      if (option === "a") {
        await named(page, "rule")
          .filter({ hasText: "[Clan]" })
          .locator('[data-name="rule-delete"]')
          .click();
        await press(page, "confirm-yes");
      } else if (option === "c") {
        await press(page, "all-classes");
        await press(page, "known-players");
        await press(page, "start-delete");
      } else {
        return;
      }
      const alone = await tryLine(page, "[Bank] Trader22 paid you 5,00M");
      expect(alone.isDoubtful, "a server without a player's form: it says nothing");
    },
  },
  still: {
    says: "a new line never moves the one under the pointer, or the one with the focus",
    async does(page, option) {
      const stream = named(page, "stream");
      const box = await stream.boundingBox();
      const under = (x, y) =>
        page.evaluate(
          ([left, top]) => {
            const row = document.elementFromPoint(left, top)?.closest("[data-row]") ?? null;
            return row === null
              ? null
              : { row: row.dataset.row, top: Math.round(row.getBoundingClientRect().top) };
          },
          [x, y],
        );
      const stays = async (read, what, seconds) => {
        const first = await read();
        expect(first !== null, `${what}: nothing is there`);
        const { came } = await linesOf(page);
        for (let i = 0; i < seconds * 5; i += 1) {
          await page.waitForTimeout(200);
          const now = await read();
          expect(
            now !== null && now.row === first.row && Math.abs(now.top - first.top) <= 1,
            `${what}: ${JSON.stringify(first)} became ${JSON.stringify(now)}`,
          );
        }
        const more = (await linesOf(page)).came - came;
        expect(more >= 3, `${what}: only ${more} lines came meanwhile`);
      };
      const [x, y] = [box.x + box.width / 2, box.y + box.height * 0.6];
      await page.mouse.move(x, y);
      await page.waitForTimeout(300);
      await make(page, "Forty adverts in a minute");
      await stays(() => under(x, y), "under the pointer, at the end", 7);
      await page.mouse.wheel(0, -260);
      await page.waitForTimeout(600);
      await stays(() => under(x, y), "under the pointer, scrolled up", 5);
      if (option === "c") {
        // On a fold that grows, closed and open.
        await page.mouse.move(box.x + box.width / 2, box.y - 30);
        await named(page, "to-the-end").click();
        await page.waitForTimeout(600);
        const fold = named(page, "fold-announcement").first();
        await fold.scrollIntoViewIfNeeded();
        const at = await fold.boundingBox();
        await page.mouse.move(at.x + 60, at.y + at.height / 2);
        await page.waitForTimeout(300);
        const on = () => under(at.x + 60, at.y + at.height / 2);
        await stays(on, "under the pointer, on a fold", 5);
        await page.mouse.down();
        await page.mouse.up();
        await page.waitForTimeout(500);
        expect(
          (await fold.getAttribute("aria-expanded")) === "true",
          "a press on the fold didn't open it",
        );
        await stays(on, "under the pointer, on an open fold", 4);
      }
      await page.mouse.move(box.x + box.width / 2, box.y - 30);
      await page.waitForTimeout(400);
      // The keys' focus: a line of option B's, a fold of option C's.
      if (option !== "a") {
        await make(page, "Forty adverts in a minute");
        const one =
          option === "b"
            ? stream.locator('[data-name="line"][tabindex="0"]')
            : stream.locator('[data-name="fold"] button').last();
        await page.keyboard.press("Tab");
        await one.focus();
        await page.waitForTimeout(400);
        await stays(
          () =>
            page.evaluate(() => {
              const row = document.activeElement?.closest("[data-row]") ?? null;
              return row === null
                ? null
                : { row: row.dataset.row, top: Math.round(row.getBoundingClientRect().top) };
            }),
          "with the focus",
          6,
        );
      }
    },
  },
  prefix: {
    says: "after the server changes its prefix, its lines are plain “Server” again and nothing breaks",
    async does(page, option) {
      await sayVotes(page, option);
      await openAll(page, option);
      const { lines } = await linesOf(page);
      const votes = withText(lines, ADVERT);
      expect(votes.length > 50, `only ${votes.length} vote adverts`);
      expect(
        votes.every(({ is }) => is !== ""),
        "a vote advert has no class after the rule",
      );
      await make(page, "The server changes its prefix");
      await make(page, "Forty adverts in a minute");
      const after = await until(
        page,
        (all) => withText(all, "[Voting] ").length >= 4,
        "lines with the new prefix are there",
      );
      for (const one of withText(after.lines, "[Voting] ")) {
        expect(
          one.is === "" && one.badge === "" && one.origin === "server",
          `"${one.text}" is "${one.is}", from "${one.origin}"`,
        );
      }
      expect(
        withText(after.lines, ADVERT).every(({ is }) => is !== ""),
        "the old adverts lost their class",
      );
      expect(after.lines.length === after.came, "a line can't be reached any more");
    },
  },
  "to-the-bot": {
    says: "a whisper and a line that names the bot are marked without any rule",
    async does(page, option, edition) {
      await openAll(page, option);
      const { lines } = await linesOf(page);
      expect(
        withText(lines, WHISPER).some(({ toBot }) => toBot === "whisper"),
        "Fieldmouse's whisper isn't marked",
      );
      await make(page, "A player whispers to the bot");
      await make(page, "A player names the bot");
      const { lines: more } = await until(
        page,
        (all) =>
          withText(all, "are you there?").length > 0 && withText(all, "still afk?").length > 0,
        "both lines are there",
      );
      expect(
        withText(more, "are you there?").at(-1).toBot === "whisper",
        "the new whisper isn't marked",
      );
      expect(withText(more, "still afk?").at(-1).toBot === "names", "its name isn't marked");
      expect(
        withText(more, PAYOUT).at(-1).is === "money",
        "the payout's line isn't marked as money",
      );
      const mark = await named(page, "bot-page").innerText();
      expect(
        mark.includes(edition === "bedrock" ? "Bedrock" : "Java"),
        `the page doesn't say ${edition}`,
      );
    },
  },
  "who-may": {
    says: "a Member reads the rules and changes none; what they suggest an admin takes",
    only: "java",
    async does(page, option) {
      await bar(page, "Member");
      await page.waitForTimeout(700);
      if (option !== "b") {
        await press(page, "chat-rules");
        if (option === "c") {
          await press(page, "known-noise");
        }
        expect((await named(page, "rules-who").count()) === 1, "it doesn't say who may");
        for (const name of ["new-rule", "new-class", "rule-edit", "to-tick", "start-delete"]) {
          expect((await named(page, name).count()) === 0, `a Member has "${name}"`);
        }
        return;
      }
      const advert = () =>
        named(page, "chat-line")
          .filter({ hasText: ADVERT })
          .last()
          .locator('[data-name="line"]')
          .click();
      await advert();
      await page.waitForTimeout(400);
      expect((await named(page, "keep").count()) === 0, "a Member can save");
      await page.keyboard.press("Escape");
      await page.waitForTimeout(400);
      // The tuning panel's other answer.
      await page.evaluate(() => {
        const at = new URLSearchParams(location.hash.slice(1));
        at.set("chat", "who:everyone");
        location.hash = at.toString();
      });
      await page.waitForTimeout(700);
      await advert();
      await page.waitForTimeout(400);
      await press(page, "choose-announcement");
      expect(
        (await named(page, "keep").innerText()).trim() === "Suggest it",
        "a Member isn't offered to suggest it",
      );
      await press(page, "keep");
      const votes = async () => withText((await linesOf(page)).lines, ADVERT);
      expect(
        (await votes()).every(({ is }) => is === ""),
        "a suggestion changed the lines by itself",
      );
      expect((await named(page, "own-suggestion").count()) === 1, "the Member isn't told");
      await bar(page, "Owner");
      await page.waitForTimeout(700);
      await press(page, "take-suggestion");
      expect(
        (await votes()).every(({ is }) => is === "announcement"),
        "the taken suggestion isn't a rule",
      );
    },
  },
  kept: {
    says: "a person's own choice is there after the app is opened again, or isn't, as the switch says",
    only: "java",
    async does(page, option) {
      if (option === "a") {
        return;
      }
      const choose = () =>
        option === "b"
          ? press(page, "chip-money")
          : (async () => {
              await press(page, "fold-announcement");
              await press(page, "never-fold");
            })();
      const isKept = async () =>
        option === "b"
          ? (await named(page, "chip-money").getAttribute("aria-pressed")) === "true"
          : (await named(page, "fold-announcement").count()) === 0;
      await choose();
      expect(await isKept(), "the choice doesn't hold at all");
      await make(page, "Close afkfleet and open it again");
      await page.waitForTimeout(900);
      expect(await isKept(), "it's gone after a new start, though it's kept on this PC");
      await page.evaluate(() => {
        const at = new URLSearchParams(location.hash.slice(1));
        at.set("chat", "keep:off");
        location.hash = at.toString();
      });
      await page.waitForTimeout(400);
      await make(page, "Close afkfleet and open it again");
      await page.waitForTimeout(900);
      expect(!(await isKept()), "it's still there after a new start, though it isn't kept");
    },
  },
};

const words = process.argv.slice(2);
const other = words.find((one) => one.startsWith("--file="));
const file = other === undefined ? FILE : resolve(other.slice("--file=".length));
const given = words.filter((one) => !one.startsWith("--"));
const OPTIONS = ["a", "b", "c"];
const EDITIONS = ["java", "bedrock"];
const all = [...OPTIONS, ...EDITIONS, ...Object.keys(CHECKS)];
const wrong = given.filter((one) => !all.includes(one));
if (wrong.length > 0) {
  throw new Error(`there's no ${wrong.join(", ")}: there are ${all.join(", ")}`);
}
const only = (of) =>
  of.some((one) => given.includes(one)) ? of.filter((one) => given.includes(one)) : of;

const browser = await chromium.launch({ channel: "msedge" });
const failed = [];
let done = 0;
for (const name of only(Object.keys(CHECKS))) {
  for (const edition of only(EDITIONS)) {
    for (const option of only(OPTIONS)) {
      const { says, does, only: alone } = CHECKS[name];
      if (alone !== undefined && alone !== edition) {
        continue;
      }
      const called = `${name}, ${option.toUpperCase()} on ${edition}: ${says}`;
      const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
      const broke = [];
      page.on("pageerror", (error) => broke.push(error.message));
      page.on("console", (line) => {
        if (line.type() === "error") {
          broke.push(line.text());
        }
      });
      try {
        await load(page, file, {
          topic: "d5",
          o: option,
          w: 800,
          ...(edition === "bedrock" ? { chat: "edition:bedrock" } : {}),
        });
        await app(page).locator(LINE).first().waitFor({ timeout: 10_000 });
        await app(page).locator(STREAM).waitFor();
        await page.waitForTimeout(500);
        await does(page, option, edition);
        expect(broke.length === 0, broke.join(", "));
        done += 1;
        console.log(`ok     ${called}`);
      } catch (error) {
        failed.push(called);
        // A check's own words can have several lines; of the browser's only the first says something.
        const words = String(error.message).split("\n");
        console.log(
          `FAILED ${called}\n       ${words.filter((one, nth) => nth === 0 || one.startsWith("         ")).join("\n")}`,
        );
      } finally {
        await page.close();
      }
    }
  }
}
await browser.close();
console.log(
  failed.length === 0 ? `${done} done. Nothing failed.` : `${done} done, ${failed.length} failed.`,
);
process.exitCode = failed.length === 0 ? 0 : 1;
