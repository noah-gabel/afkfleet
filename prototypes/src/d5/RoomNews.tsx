// What the room's name says about the chat while another room is open: a dot, once something was said to the
// bot or a payment line came. Everything else goes on all the time, and is nothing new.
import { useState } from "react";
import type { Bot } from "../shared/world/types";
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
