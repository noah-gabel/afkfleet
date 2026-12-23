// What the bar's "Make it happen" does to the bot whose page is open: every state of a job somebody
// should be able to see without waiting for chance. "Start over" undoes all of it.
import { happened, withBot } from "./change";
import { kicked } from "./life";
import { skipped, stoppedOverPayout } from "./pass";
import { inLobby, isOnSpot, movedOff, putBack } from "./post";
import { askedNow, jobDoing, sellsByItself, tooLong } from "./turns";
import type { BotTurns } from "./turnTypes";
import type { World } from "./types";

/**
 * `no-sale` and `sells-again`: the fake server takes no sale, or takes them again. `off` and `back`: the
 * bot stands a few blocks beside its spot, or on it again. `lobby`: the server restarts. `fault`: its job
 * breaks. `no-answer`: a payout goes out, and the server never answers. `kick`: it's gone and comes back.
 * `stop-over`: it's stopped, and its payout comes due without it.
 */
export type Made =
  | "no-sale"
  | "sells-again"
  | "off"
  | "back"
  | "lobby"
  | "fault"
  | "no-answer"
  | "kick"
  | "stop-over";

/** For how long the lobby has it, in real seconds: long enough to read what the page says. */
const LOBBY = 12;

export function made(world: World, what: Made, name: string): World {
  const turned = (change: (turns: BotTurns) => BotTurns) =>
    withBot(world, name, (bot) =>
      bot.turns === null ? bot : { ...bot, turns: change(bot.turns) },
    );
  switch (what) {
    case "no-sale": {
      const turns = world.bots.find((bot) => bot.name === name)?.turns;
      const sells = turns == null ? null : sellsByItself(turns.plan);
      if (turns == null || sells === null) {
        return world;
      }
      const none = turned((now) => ({
        ...now,
        noSales: true,
        turn: now.turn?.kind === "sell" ? null : now.turn,
        waiting: now.waiting.filter((one) => one.key !== sells.key),
      }));
      // The minutes pass at once: nobody should have to wait for them.
      const over = (turns.sellsSince ?? world.clock) + tooLong(sells.when) * 60;
      return skipped(none, over + 1 - world.clock);
    }
    case "sells-again":
      return turned((turns) => ({ ...turns, noSales: false }));
    case "off":
      return turned(movedOff);
    case "back":
      return turned(putBack);
    case "lobby":
      return turned((turns) => inLobby(turns, world.clock + LOBBY * world.speed));
    case "fault": {
      const plan = world.bots.find((bot) => bot.name === name)?.turns?.plan;
      const fault = { at: world.clock, id: faultId(world) };
      const broken = turned((turns) => ({ ...turns, turn: null, waiting: [], fault }));
      const job = plan === undefined ? "The job" : jobDoing(plan);
      return happened(
        { ...broken, faults: [{ ...fault, bot: name, job }, ...world.faults] },
        { kind: "bot", phrase: "stopped its job: a fault in it", bot: name, byItself: true },
      );
    }
    case "no-answer":
      return turned((turns) => ({ ...askedNow(turns, "payout"), willHang: true }));
    case "kick":
      return kicked(world, name);
    case "stop-over":
      return stoppedOverPayout(world, name);
  }
}

/** A number an admin can look up: short enough to read out. */
function faultId(world: World): string {
  const hash = (world.nextId * 48_271 + Math.floor(world.clock) * 16_807) % 0xff_ff_ff;
  const [left, right] = [hash % 0xfff, Math.floor(hash / 0xfff) % 0xfff];
  const part = (value: number) => value.toString(16).toUpperCase().padStart(3, "0");
  return `F-${part(left)}-${part(right)}`;
}

/** Why `what` can't happen to the bot `name` now, in plain words; null if it can. */
export function cannotMake(world: World, what: Made, name: string): string | null {
  const bot = world.bots.find((one) => one.name === name);
  const turns = bot?.turns;
  if (bot === undefined || turns == null) {
    return "Only in topic D3";
  }
  const payout = [...turns.plan.tasks, ...(turns.plan.resting ?? [])].find(
    (one) => one.kind === "payout",
  );
  if (what === "stop-over") {
    return payout?.when.at === "schedule" ? null : "It has no payout on a schedule";
  }
  if (bot.state !== "online") {
    return `${name} isn't online`;
  }
  switch (what) {
    case "no-sale":
      return sellsByItself(turns.plan) === null ? "Its job doesn't sell" : null;
    case "sells-again":
      return turns.noSales ? null : "It already does";
    case "off":
    case "lobby":
      if (turns.plan.post === undefined) {
        return "Its job has no spot";
      }
      return isOnSpot(turns) ? null : "It isn't on its spot";
    case "back":
      return turns.away === null ? "It hasn't been moved" : null;
    case "fault":
      return turns.fault === null ? null : "Its job is broken already";
    case "no-answer":
      return turns.plan.tasks.some((one) => one.kind === "payout")
        ? null
        : "Its job has no payout set up";
    case "kick":
      return null;
  }
}
