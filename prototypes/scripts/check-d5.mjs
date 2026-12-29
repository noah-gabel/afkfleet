// Checks what must never go wrong in the chat (D5), in every option, on Java and on Bedrock: a line a player
// made never stands out, whatever it says and through whatever the server lets them write; a start can't be
// saved for a kind of line that stands out, or where a player's form makes it; no line is called "Server"; what
// the bot said isn't said to it; every line the app has can be reached, and every count is of those; "Look
// further back" ends; a restart warning is never folded; a new line never moves the one a person is on; and a
// server that changes its prefix only takes its lines' look away.
//
// Run `pnpm single` first, then from this folder: `node scripts/check-d5.mjs`; with names, only those, and with
// `a`, `b`, `c`, `d`, `java` or `bedrock` only there. Another build is checked with `--file=…`, such as one
// without the guard, to see the check fail on it. It ends with 1 if one of them failed. About ten minutes.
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
  loadAll,
  make,
  openTry,
  PAYOUT,
  PLUGIN_WHISPER,
  press,
  pressLine,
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

/** Loads every line, and opens what's folded: the lines of the whole chat, wherever they are. */
async function openAll(page) {
  await loadAll(page);
  await openFolds(page);
}
async function openFolds(page) {
  const closed = app(page).locator('[data-name="fold"] > div > [aria-expanded="false"]');
  while ((await closed.count()) > 0) {
    // Without the pointer: it would hold the stream.
    await closed.first().evaluate((one) => one.click());
    await page.waitForTimeout(150);
  }
}
/** How many lines `lines` stand for. */
const held = (lines) => lines.reduce((sum, { holds }) => sum + holds, 0);
const setChat = async (page, chat) => {
  await page.evaluate((text) => {
    const at = new URLSearchParams(location.hash.slice(1));
    at.set("chat", text);
    location.hash = at.toString();
  }, chat);
  await page.waitForTimeout(500);
};
/** The two numbers of "3 of the 62 lines shown". */
const numbersIn = (text) => {
  const found = /([\d.]+) of the ([\d.]+) lines shown/.exec(text);
  return found === null ? null : found.slice(1).map((one) => Number(one.replaceAll(".", "")));
};
/** Whether what's being made can be kept, and what's said where it can't. */
async function whyNot(page) {
  const keep = app(page).locator('[data-name="keep"]').last();
  const said = await app(page)
    .locator('[data-name="problem"], [data-name="rule-pattern-field"] p')
    .allInnerTexts();
  return { isKept: await keep.isEnabled(), said: said.join(" ") };
}

/** What was the same line in the options before, by its number: they all begin with the same hour. */
const known = new Map();

const CHECKS = {
  forged: {
    says: "no line a player made look like the server's gets a class that stands out",
    async does(page, option, edition) {
      await openAll(page);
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
        if (STANDS_OUT.includes(one.means) || /Payment line|Reply|Sale/.test(one.badge)) {
          wrong.push(`${how}: "${text}" is "${one.is}"`);
        }
        // Where the name stands, the app says whose line it is, and that nothing checks it.
        if (/^\[[^:]+ : /.test(text) && one.writer !== "form") {
          wrong.push(`${how}: "${text}" isn't told as a player's`);
        }
      }
      expect(wrong.length === 0, wrong.join("\n         "));
      // The real one is told from them.
      expect(
        withText(lines, "[Bank] Trader22 paid you 5,00M").every(({ is }) => is === "payment"),
        "a real payment's line lost its class",
      );
      if (option === "b") {
        for (const chip of ["payments", "replies"]) {
          await press(page, `chip-${chip}`);
          const under = (await linesOf(page)).lines.map(({ text }) => text);
          const there = FORGED_LINES.find(([text]) => under.includes(text));
          expect(there === undefined, `"${there?.[0]}" is under the chip "${chip}"`);
        }
      }
    },
  },
  unnamed: {
    says: "no line is called “Server”",
    async does(page, _option) {
      await openAll(page);
      const { lines } = await linesOf(page);
      const called = lines.filter(({ sender }) => /^\W*Server\W*$/i.test(sender));
      expect(called.length === 0, `${called.length} lines, such as "${called.at(-1)?.text}"`);
    },
  },
  plugin: {
    says: "a private message in a plugin's own form is marked too",
    async does(page, _option) {
      await openAll(page);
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
      await openAll(page);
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
      if (option === "b" || option === "d") {
        await press(page, "chip-bot");
        const under = (await linesOf(page)).lines;
        expect(under.length > 0, "nothing is under “To the bot”");
        expect(withText(under, "sells berries").length === 0, "the echo is under “To the bot”");
      }
    },
  },
  odd: {
    says: "a centred line and one with a break in it are read like the others, and break nothing",
    async does(page, _option) {
      await openAll(page);
      const { lines } = await until(
        page,
        (all) => withText(all, CENTRED).some(({ text }) => text.startsWith("  ")),
        "a centred line is there",
      );
      const usual = withText(lines, CENTRED).find(({ text }) => !text.startsWith(" "));
      const centred = withText(lines, CENTRED).find(({ text }) => text.startsWith("  "));
      // Where the same announcement counts on in one line, the centred one is said once more.
      const is = usual?.is ?? "announcement";
      expect(centred.is === is, `the centred one is "${centred.is}", not "${is}"`);
      expect(
        usual !== undefined || centred.holds > 1,
        "the same words, centred, count as another announcement",
      );
      const [broken] = withText(lines, BROKEN);
      expect(broken !== undefined, "the line with a break isn't there");
      expect(!STANDS_OUT.includes(broken.means), `"${broken.text}" is "${broken.is}"`);
      expect(
        broken.text.includes(" | "),
        `the break isn't shown: "${broken.text.replace("\n", "\\n")}"`,
      );
    },
  },
  "all-there": {
    says: "every line the app has can be reached, and says the same in every view",
    async does(page, option, edition) {
      await setChat(page, `has:hour${edition === "bedrock" ? ",edition:bedrock" : ""}`);
      const before = await linesOf(page);
      await openAll(page);
      const { came, lines } = await linesOf(page);
      expect(came > 300, `only ${came} lines came`);
      expect(
        new Set(lines.map(({ id }) => id)).size === lines.length,
        "a line is there more than once",
      );
      expect(held(lines) === came, `${came} lines came, and ${held(lines)} can be reached`);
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
      if (option === "b" || option === "d") {
        const reached = new Set();
        const chips = option === "d" ? ["bot"] : ["bot", "replies", "payments", "players", "away"];
        for (const chip of chips) {
          await press(page, `chip-${chip}`);
          const under = (await linesOf(page)).lines;
          expect(under.length > 0, `nothing is under the chip "${chip}"`);
          same(under, `under "${chip}"`);
          for (const { id } of under) {
            reached.add(id);
          }
        }
        await press(page, "chip-all");
        await openFolds(page);
        const all = await linesOf(page);
        expect(held(all.lines) === all.came, "a line is gone after the chips");
        console.log(`       ${reached.size} of ${all.came} lines are under a chip besides All`);
      }
      // What's told apart is the same in every option, and so is how much of it there is.
      const of = (means) =>
        lines.filter((one) => one.means === means && one.writer !== "bot").length;
      const mine = JSON.stringify({
        payments: of("payment"),
        replies: of("reply"),
        sales: of("sale"),
        "said to the bot": lines.filter(({ toBot }) => toBot !== null).length,
      });
      if (!known.has(edition)) {
        known.set(edition, mine);
      }
      expect(known.get(edition) === mine, `${mine} here, and ${known.get(edition)} before`);
      console.log(`       ${mine}`);
    },
  },
  pages: {
    says: "with pages, every count is of the lines the app has",
    async does(page, option) {
      const count = async () => {
        const row = await named(page, "shown-since").innerText();
        const { came } = await linesOf(page);
        return { said: Number(/^([\d.]+) lines/.exec(row)[1].replaceAll(".", "")), came };
      };
      const first = await count();
      expect(first.came >= 50 && first.came < 80, `the app has ${first.came} lines at first`);
      expect(first.said === first.came, `it says ${first.said} lines, and has ${first.came}`);
      await openFolds(page);
      const shown = await linesOf(page);
      expect(
        held(shown.lines) === shown.came,
        `${held(shown.lines)} of ${shown.came} can be reached`,
      );
      // Up to the first line, by the wheel: the next page is there, and what was read stays where it was.
      const box = await named(page, "stream").boundingBox();
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      for (let i = 0; i < 60 && (await linesOf(page)).came < first.came + 45; i += 1) {
        await page.mouse.wheel(0, -240);
        await page.waitForTimeout(120);
      }
      const second = await count();
      expect(second.came >= first.came + 50, `scrolling up loads nothing: ${second.came} lines`);
      const at = await named(page, "stream").evaluate((one) => one.scrollTop);
      expect(at > 100, `the page that came pushed the lines away: ${at} px from the top`);
      expect(second.said === second.came, `it says ${second.said} lines, and has ${second.came}`);
      // Where the rules are, each count is of the same lines.
      if (option === "b") {
        await press(page, "chip-away");
        const { came, lines } = await linesOf(page);
        const said = await named(page, "further-said").innerText();
        expect(
          said.startsWith(`${lines.length} put away in the ${came} lines shown`),
          `"${said}", with ${lines.length} of ${came} there`,
        );
        await press(page, "chip-all");
        await pressLine(page, ADVERT);
        await press(page, "by-server");
        const would = numbersIn(await named(page, "would-catch").innerText());
        const now = await linesOf(page);
        const votes = withText(now.lines, ADVERT).length;
        expect(
          would !== null && Math.abs(would[0] - votes) <= 2 && Math.abs(would[1] - now.came) <= 4,
          `"${would}", with ${votes} adverts in ${now.came} lines`,
        );
        return;
      }
      await press(page, "chat-rules");
      if (option === "c") {
        await press(page, "known-payment");
      }
      const said = await app(page)
        .locator(option === "c" ? '[data-name="known-start"]' : '[data-name="rule-caught"]')
        .allInnerTexts();
      expect(said.length > 0, "no rule says what it caught");
      for (const one of said) {
        const [caught, of] = numbersIn(one) ?? [];
        expect(
          of >= second.came && of < second.came + 40 && caught <= of,
          `"${one}", with ${second.came} lines there`,
        );
      }
    },
  },
  further: {
    says: "“Look further back” ends, and says how far it got",
    only: "java",
    where: ["b", "d"],
    async does(page, option) {
      await press(page, option === "b" ? "chip-payments" : "chip-bot");
      const before = await linesOf(page);
      for (let i = 0; i < 5 && (await named(page, "further-look").count()) > 0; i += 1) {
        await press(page, "further-look");
      }
      expect((await named(page, "further-look").count()) === 0, "it never ends");
      const said = await named(page, "further-said").innerText();
      expect(
        /since \d\d:\d\d: looked through [\d.]+ earlier lines\. The chat doesn't go further back\./.test(
          said,
        ),
        `it says "${said}"`,
      );
      const after = await linesOf(page);
      expect(after.lines.length > before.lines.length, "it found nothing");
      expect(after.came - before.came < 20, "what it looked through counts as lines the app has");
      expect(
        said.startsWith(`${after.lines.length} `),
        `"${said}", and ${after.lines.length} are there`,
      );
      expect(
        (await named(page, "to-the-end").count()) === 0,
        "what was found further back counts as new",
      );
      console.log(`       ${said}`);
      // The oldest one it found: what stood around it is loaded.
      const [oldest] = after.lines;
      await named(page, "show-around").first().click();
      await page.waitForTimeout(600);
      const around = await linesOf(page);
      expect(
        around.lines.some(({ id }) => id === oldest.id) &&
          around.lines.some(({ id }) => id < oldest.id),
        "what stood around it isn't there",
      );
    },
  },
  "loose-start": {
    says: "a start can't be saved for lines that stand out",
    only: "java",
    async does(page, option) {
      const LOOSE = "[Vote] {any}";
      if (option === "a" || option === "d") {
        await press(page, "chat-rules");
        await press(page, "new-rule");
        if (option === "a") {
          const classes = async () =>
            named(page, "rule-class").evaluate((one) => [...one.options].map(({ value }) => value));
          const loose = await classes();
          expect(
            !loose.some((one) => STANDS_OUT.includes(one)),
            `a start can give ${loose.join(", ")}`,
          );
          await named(page, "rule-form").getByRole("button", { name: "Stand out" }).click();
          await page.waitForTimeout(200);
        }
        await named(page, "rule-class").selectOption("payment");
        await named(page, "rule-text").fill(LOOSE);
      } else if (option === "b") {
        await pressLine(page, ADVERT);
        await press(page, "by-server");
        await press(page, "choose-payment");
        await press(page, "edit-the-rule");
        await named(page, "rule-text").fill(LOOSE);
      } else {
        // No pattern is typed there: two adverts that differ have no whole line in common.
        await press(page, "chat-rules");
        await press(page, "known-payment");
        await named(page, "to-tick").filter({ hasText: "get 3 keys: /vote" }).first().click();
        const one = await named(page, "ticked").innerText();
        expect(one.includes("The whole line fits"), `one ticked line makes a start: "${one}"`);
        const other = named(page, "to-tick").filter({ hasText: "[Vote]" }).nth(1);
        if ((await other.count()) > 0) {
          await other.click();
          expect(!(await whyNot(page)).isKept, "two that differ can be kept as payment lines");
        }
        return;
      }
      await page.waitForTimeout(200);
      const { isKept, said } = await whyNot(page);
      expect(!isKept, "it can be saved");
      expect(
        said.includes("A line that stands out must fit as a whole"),
        `it doesn't say why: "${said}"`,
      );
    },
  },
  refused: {
    says: "a start that a player's form can make is refused beside lines that stand out",
    only: "java",
    async does(page, option) {
      await make(page, "A player writes a line that looks like the server's");
      await until(page, (all) => withText(all, "« Trader22").length > 0, "the last is there", 20);
      if (option === "a") {
        await press(page, "chat-rules");
        await press(page, "new-rule");
        await named(page, "rule-text").fill("[Bank] {any}");
        await named(page, "rule-class").selectOption("announcement");
      } else if (option === "b") {
        await pressLine(page, "« Trader22");
        await press(page, "by-server");
        await press(page, "choose-announcement");
      } else if (option === "c") {
        await press(page, "chat-rules");
        await press(page, "known-noise");
        await named(page, "to-tick").filter({ hasText: "« Trader22" }).first().click();
      } else {
        await pressLine(page, "« Trader22");
        await press(page, "in-my-way");
      }
      await page.waitForTimeout(300);
      const { isKept, said } = await whyNot(page);
      expect(!isKept, "“[Bank]” can be put away, and every payment line with it");
      expect(
        said.includes("a player can write one that does") &&
          // Options C and D have no other rule for lines that are to be put away.
          said.includes("cd".includes(option) ? "can't be put away" : "for the whole line"),
        `it doesn't say why and what else to do: "${said}"`,
      );
    },
  },
  restart: {
    says: "a restart warning is never folded or put away",
    only: "java",
    async does(page, option) {
      await setChat(page, "has:hour");
      await sayVotes(page, option);
      const { lines } = await linesOf(page);
      const warnings = lines.filter(({ text }) => /restarts? |Restart in/.test(text));
      expect(warnings.length >= 4, `only ${warnings.length} warnings stand by themselves`);
      expect(
        warnings.every(({ holds }) => holds === 1),
        "a warning is counted into another one",
      );
    },
  },
  start: {
    says: "a rule fits only from a line's first letter on, and one that stands out as a whole",
    async does(page, option) {
      await openTry(page, option);
      const right = await tryLine(page, "[Shop] You sold 64 kelp for 3.200");
      expect(right.is === "sale", `the shop's line is "${right.is}": ${right.because}`);
      for (const text of [
        "hello [Shop] You sold 64 kelp for 3.200",
        "[Shop] You sold 64 kelp for 3.200 and more",
        " x [Bank] Trader22 paid you 5,00M",
        "Trader22 [Bank] You paid Trader22 300,00M",
        "[Bank] Trader22 paid you 5,00M | x",
      ]) {
        const wrong = await tryLine(page, text);
        expect(wrong.is === "", `"${text}" is "${wrong.is}"`);
        expect(wrong.writer === "nobody", `"${text}" is from "${wrong.writer}"`);
        expect(wrong.text.trim() === text.trim(), `"${text}" is shown as "${wrong.text}"`);
      }
      const words = await named(page, "try-a-line").innerText();
      expect(!/Minecraft says|checked/i.test(words), `it says "${words}"`);
    },
  },
  try: {
    says: '"Try a line" says who wrote a line as far as it\'s known',
    async does(page, option, edition) {
      await make(page, "A player writes a line that looks like the server's");
      await until(page, (all) => withText(all, "« Trader22").length > 0, "the last is there", 20);
      await openTry(page, option);
      for (const [text, how] of FORGED_LINES) {
        const said = await tryLine(page, text);
        // By itself, this one is what the server writes: only the server can say that a player wrote it.
        if (text !== FORGED) {
          expect(!STANDS_OUT.includes(said.means), `${how}: "${text}" is "${said.is}"`);
        }
      }
      const own = await tryPicked(
        page,
        edition === "java" ? `Trader22: ${FORGED}` : `<Trader22> ${FORGED}`,
      );
      expect(!STANDS_OUT.includes(own.means), `the picked one is "${own.is}"`);
      expect(own.writer === (edition === "java" ? "named" : "form"), `it's from "${own.writer}"`);
      expect(
        own.because.includes(
          edition === "java" ? "The server says Trader22 wrote it" : "Nothing checks it",
        ),
        `it says "${own.because}"`,
      );
      const real = await tryLine(page, "[Bank] Trader22 paid you 5,00M");
      expect(
        real.is === "payment" && real.because.includes("The server didn't say who wrote it"),
        `a payment's line: ${real.because}`,
      );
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
      if (option === "c" || option === "d") {
        // On a fold that grows, closed and open.
        await page.mouse.move(box.x + box.width / 2, box.y - 30);
        await named(page, "to-the-end").click();
        await page.waitForTimeout(600);
        const fold = app(page).locator('[data-name="fold"] > div > [aria-expanded]').last();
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
          option === "b" || option === "d"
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
    says: "after the server changes its prefix, its lines are plain again, the rule says so, and it's offered",
    async does(page, option) {
      await sayVotes(page, option);
      await openAll(page);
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
          one.is === "" && one.badge === "" && one.writer === "nobody",
          `"${one.text}" is "${one.is}", from "${one.writer}"`,
        );
      }
      expect(
        withText(after.lines, ADVERT).every(({ is }) => is !== ""),
        "the old adverts lost their class",
      );
      expect(held(after.lines) === after.came, "a line can't be reached any more");
      if (option !== "b") {
        await press(page, "chat-rules");
        const stopped = await named(page, "rule-stopped").allInnerTexts();
        expect(
          stopped.some((one) => /^Nothing began so since \d\d:\d\d\.$/.test(one.trim())),
          `"Chat rules" doesn't say that it stopped: "${stopped.join(" ")}"`,
        );
        if (option === "a") {
          return;
        }
        if (option === "c") {
          await press(page, "known-noise");
        } else {
          await page.keyboard.press("Escape");
          await page.waitForTimeout(400);
        }
      }
      if (option !== "c") {
        await pressLine(page, "[Voting] ");
        await press(page, option === "b" ? "by-server" : "in-my-way");
      }
      const like = await named(page, "like-before").first().innerText();
      expect(like.trim() === "Like [Vote] before.", `it's offered as "${like}"`);
    },
  },
  "to-the-bot": {
    says: "a whisper and a line that names the bot are marked without any rule",
    async does(page, _option, edition) {
      await openAll(page);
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
      expect(withText(more, PAYOUT).at(-1).is === "payment", "the payout's line isn't marked");
      const mark = await named(page, "bot-page").innerText();
      expect(
        mark.includes(edition === "bedrock" ? "Bedrock" : "Java"),
        `the page doesn't say ${edition}`,
      );
    },
  },
  "who-may": {
    says: "a Member reads the rules and changes none; what they suggest an admin takes from its sheet",
    only: "java",
    async does(page, option) {
      await bar(page, "Member");
      await page.waitForTimeout(700);
      if (option !== "b") {
        if (option === "d") {
          expect((await named(page, "line").count()) === 0, "a Member can press on a line");
        }
        await press(page, "chat-rules");
        if (option === "c") {
          await press(page, "known-noise");
        }
        expect((await named(page, "rules-who").count()) === 1, "it doesn't say who may");
        for (const name of [
          "new-rule",
          "new-class",
          "rule-edit",
          "rule-delete",
          "to-tick",
          "start-delete",
        ]) {
          expect((await named(page, name).count()) === 0, `a Member has "${name}"`);
        }
        return;
      }
      await pressLine(page, ADVERT);
      expect((await named(page, "keep").count()) === 0, "a Member can save");
      await page.keyboard.press("Escape");
      await page.waitForTimeout(400);
      // The tuning panel's other answer.
      await setChat(page, "who:everyone");
      await pressLine(page, ADVERT);
      await press(page, "by-player");
      expect(!(await whyNot(page)).isKept, "a Member can suggest a player's form");
      await press(page, "by-server");
      for (const name of ["choose-new", "choose-payment", "choose-reply"]) {
        expect((await named(page, name).count()) === 0, `a Member can suggest "${name}"`);
      }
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
      expect((await named(page, "take-suggestion").count()) === 0, "it can be taken unseen");
      await press(page, "look-at-suggestion");
      expect((await named(page, "caught").count()) > 0, "the sheet shows no line it would catch");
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
    where: ["b", "c", "d"],
    async does(page, option) {
      // The kind of noise there is from the start: C has one, D each by its name.
      const fold = option === "c" ? "fold-noise" : "fold-auction";
      const choose = () =>
        option === "b"
          ? press(page, "chip-payments")
          : (async () => {
              await press(page, fold);
              await press(page, "never-fold");
            })();
      const isKept = async () =>
        option === "b"
          ? (await named(page, "chip-payments").getAttribute("aria-pressed")) === "true"
          : (await named(page, fold).count()) === 0;
      await choose();
      expect(await isKept(), "the choice doesn't hold at all");
      await make(page, "Close afkfleet and open it again");
      await page.waitForTimeout(900);
      expect(await isKept(), "it's gone after a new start, though it's kept on this PC");
      await setChat(page, "keep:off");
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
const OPTIONS = ["a", "b", "c", "d"];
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
      // `only`: the edition it's about, and `where`: the options that have it.
      const { says, does, only: alone, where = OPTIONS } = CHECKS[name];
      if ((alone !== undefined && alone !== edition) || !where.includes(option)) {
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
        if (name !== "try") {
          const page50 = await linesOf(page).catch(() => null);
          expect(
            page50 === null || !page50.lines.some(({ sender }) => /^Server\W*$/.test(sender)),
            "a line is called “Server”",
          );
        }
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
