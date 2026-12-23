// A bot's last payout and what caused it: on what pays out, and in the status. A payout by time and one
// by amount send the same money to the same player, so only the reason tells them apart.
import { useManages } from "../../frame/rights";
import { money, timeOfDay } from "../format";
import { dateOf } from "../world/events";
import type { Bot } from "../world/types";
import { useWorld } from "../world/world";

const DAY = 24 * 3_600;

/** The last payout of `bot` under `key`, or under any; with its day, how much, and what caused it. */
function words(bot: Bot, clock: number, manages: boolean, key?: string): string | null {
  const paid = Object.entries(bot.turns?.paid ?? {})
    .filter(([one]) => key === undefined || one === key)
    .map(([, payment]) => payment)
    .toSorted((one, other) => other.at - one.at)[0];
  if (paid === undefined) {
    return null;
  }
  const days = Math.floor(clock / DAY) - Math.floor(paid.at / DAY);
  const day =
    days === 0
      ? `at ${timeOfDay(paid.at)}`
      : days === 1
        ? `yesterday at ${timeOfDay(paid.at)}`
        : `on ${dateOf(paid.at)}`;
  // How much, and an amount or a schedule as its cause, are for who manages the bot.
  return manages ? `Paid out ${money(paid.money)} ${day}: ${paid.why}` : `Paid out ${day}`;
}

/** The last payout of the task `task`, or of the whole bot; nothing before the first. */
export function LastPayout({ bot, task }: { bot: Bot; task?: string }) {
  const { world } = useWorld();
  const said = words(bot, world.clock, useManages()(bot), task);
  return said === null ? null : (
    <p data-name="last-payout" className="text-note">
      {said}
    </p>
  );
}
