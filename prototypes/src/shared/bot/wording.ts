// What somebody without Manage on a shared bot isn't told (D3-8, D3-12): who got a payout and how much, in
// the timeline as in the chat. That there was one they see like everybody else.
import { useManages } from "../../frame/rights";
import type { Bot, ChatLine, FleetEvent } from "../world/types";
import { useWorld } from "../world/world";

/** What happened, in words the person may read. */
export function useEventWords(): (event: FleetEvent) => string {
  const { world } = useWorld();
  const manages = useManages();
  return ({ kind, bot: name, phrase }) => {
    const bot = world.bots.find((one) => one.name === name);
    return kind === "payout" && bot !== undefined && !manages(bot) && phrase.startsWith("paid out")
      ? "paid out"
      : phrase;
  };
}

/** The same for a line of the server's in the bot's chat. */
export function useChatWords(bot: Bot): (line: ChatLine) => string {
  const manages = useManages()(bot);
  // Whatever words a server confirms a payout in: they name who got it.
  const paid = bot.turns?.plan.tasks.flatMap(({ to }) => (to === "" ? [] : [to])) ?? [];
  const isPayout = (text: string) =>
    text.startsWith("You paid ") || paid.some((name) => text.includes(name));
  return ({ from, text }) =>
    from === null && !manages && isPayout(text) ? "The payout went out" : text;
}
