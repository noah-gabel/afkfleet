// What the tuning panel's "Motions" makes happen, so a motion can be seen without waiting for it: real
// changes in the fake world, which the screens then show as they show any other.
import { asked, chatted, happened, withBot } from "./change";
import { withMore } from "./items";
import type { World } from "./types";

/**
 * `needs`: a bot needs its person, or no longer. `item`: a stack comes in. `sold`: some go. `shifted`:
 * one changes its slot. `hurt` and `healed`: its hearts and its hunger.
 */
export type Shown = "needs" | "money" | "item" | "shifted" | "sold" | "line" | "hurt" | "healed";

/** How much "money" adds: every digit of a balance changes. */
const MONEY = 12_345_678;

/** `world` once the person asked to see `what` happen to the bot `name`. */
export const shown = (world: World, what: Shown, name: string): World =>
  asked(changed(world, what, name));

function changed(world: World, what: Shown, name: string): World {
  switch (what) {
    case "needs":
      return {
        ...world,
        accounts: world.accounts.map((account) =>
          account.name === name
            ? { ...account, state: account.state === "sign-in" ? "linked" : "sign-in" }
            : account,
        ),
      };
    case "money":
      return withBot(world, name, (bot) => ({
        ...bot,
        balance: bot.balance + MONEY,
        turns: bot.turns && { ...bot.turns, moved: { amount: MONEY, at: world.clock } },
      }));
    case "item":
      return withBot(world, name, (bot) => ({
        ...bot,
        slots: withMore(bot.slots, "Honey bottle", 64).slots,
      }));
    case "shifted":
      return withBot(world, name, (bot) => {
        const [from, to] = [
          bot.slots.findIndex((slot, at) => at >= 9 && slot !== null),
          bot.slots.lastIndexOf(null),
        ];
        const stack = bot.slots[from];
        return stack == null || to < 0
          ? bot
          : {
              ...bot,
              slots: bot.slots.map((slot, at) => (at === from ? null : at === to ? stack : slot)),
            };
      });
    case "hurt":
      return withBot(world, name, (bot) => ({
        ...bot,
        health: Math.max(1, bot.health - 7),
        hunger: Math.max(1, bot.hunger - 5),
      }));
    case "healed":
      return withBot(world, name, (bot) => ({
        ...bot,
        health: Math.min(20, bot.health + 7),
        hunger: Math.min(20, bot.hunger + 5),
      }));
    case "sold": {
      let left = 4;
      return withBot(world, name, (bot) => ({
        ...bot,
        slots: bot.slots.map((slot, at) => {
          // The hotbar holds its tools.
          if (slot === null || at < 9 || left === 0) {
            return slot;
          }
          left -= 1;
          return null;
        }),
      }));
    }
    case "line":
      return chatted(
        happened(world, { kind: "bot", phrase: `looked at ${name}`, bot: name }),
        (bot) => bot.name === name,
        [{ from: "robin", text: "is that a bot?" }],
      );
  }
}
