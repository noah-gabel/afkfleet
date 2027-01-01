// The foot of the chat's room: the line to say something, "Pause updates" and, in the same row, whatever an
// option leads on to. One row, since the room is low in a small window.
import type { ReactNode } from "react";
import { ChatSay } from "../shared/bot/ChatSay";
import { PauseUpdates } from "../shared/pause";
import type { Bot } from "../shared/world/types";
import type { usePaused } from "./reads";

export function ChatFoot({
  bot,
  paused,
  children,
}: {
  bot: Bot;
  paused: ReturnType<typeof usePaused>;
  children?: ReactNode;
}) {
  return (
    <div className="mt-2 flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1.5">
      <div className="min-w-48 flex-1 [&_form]:mt-0">
        <ChatSay bot={bot} />
      </div>
      {/* Wide enough for its count: the switch stays where it is as that grows. */}
      <PauseUpdates paused={paused} className="w-52 shrink-0" />
      {children}
    </div>
  );
}

/** The room itself: its height is the lines'. `came`: how many lines there are, all of them within reach. */
export function ChatBox({ came, children }: { came: number; children: ReactNode }) {
  return (
    <section
      data-name="chat"
      data-came={came}
      aria-label="Chat"
      className="flex min-h-0 flex-1 flex-col surface-card pad-card"
    >
      {children}
    </section>
  );
}
