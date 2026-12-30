// What the room's name says about the chat while another room is open. Options A and B: a dot, once something
// was said to the bot or a payment line came. Options C and D: how many lines said to the bot weren't in sight
// yet. Everything else goes on all the time, and is nothing new.
import { useCallback, useState } from "react";
import { useChatSwitches } from "../frame/chat";
import { CountBadge } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { useReads } from "./reads";

export function RoomNews({ bot, isOpen }: { bot: Bot; isOpen: boolean }) {
  const reads = useReads(bot);
  const last =
    reads.findLast(({ toBot, gives }) => toBot !== null || gives?.meaning === "payment")?.id ?? 0;
  const [seen, setSeen] = useState(last);
  if (isOpen && seen !== last) {
    setSeen(last);
  }
  return isOpen || seen === last ? null : (
    <span data-name="room-news" className="absolute top-1 right-1 size-2 rounded-full bg-count">
      <span className="sr-only">, something new</span>
    </span>
  );
}

/** The most a count on a name says: anybody can write to the bot, and as often as they like. */
const MOST = 9;
export const upTo9 = (many: number): string => (many > MOST ? `${MOST}+` : String(many));

/** On the room's name: how many lines said to the bot the person hasn't had in sight yet. */
export function SaidCount({ bot }: { bot: Bot; isOpen: boolean }) {
  const { world } = useWorld();
  const reads = useReads(bot);
  const { chat } = world;
  const seen = new Set(chat?.mine[world.me]?.seen ?? []);
  const from = chat?.lookedAt ?? 0;
  const many = reads.filter(({ id, toBot }) => toBot !== null && id > from && !seen.has(id)).length;
  return many === 0 ? null : (
    <span data-name="said-count" className="ml-1.5 inline-flex align-middle">
      <CountBadge count={many} most={MOST} what={`, ${upTo9(many)} said to the bot`} />
    </span>
  );
}

/** Notes which lines said to the bot were in sight: until then each counts on the room's name. */
export function useSeen(): (rows: readonly HTMLElement[]) => void {
  const { world, act } = useWorld();
  const { keep } = useChatSwitches();
  const seen = world.chat?.mine[world.me]?.seen;
  const isKept = keep === "on";
  return useCallback(
    (rows) => {
      const more = rows
        .filter(({ dataset }) => dataset.toBot !== undefined)
        .map(({ dataset }) => Number(dataset.row))
        .filter((id) => seen?.includes(id) !== true);
      if (more.length > 0) {
        const change = { seen: [...(seen ?? []), ...more] };
        act({ type: "chat", step: { do: "mine", isKept, change } });
      }
    },
    [seen, act, isKept],
  );
}
