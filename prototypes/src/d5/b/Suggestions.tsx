// Option B, where everybody may say what a line is: what somebody without the right suggested, under the lines
// it's about, with one press to take it (as D9-7 does it for a payout's reply). It stands under the stream, so
// one that comes by itself moves no line.
import { useMemo, useState } from "react";
import { whenOf } from "../../d3/a/Fault";
import { useChatSwitches } from "../../frame/chat";
import { useAppWindow, useIsCompact } from "../../frame/window";
import { count } from "../../shared/format";
import { Button } from "../../shared/ui";
import { classOf, type Read } from "../../shared/world/chatRules";
import { type Suggested, setOf } from "../../shared/world/room";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { withDraft, wouldCatch } from "../draft";
import { ClassMark } from "../looks";
import { lastLines } from "../reads";

export function Suggestions({ bot, reads }: { bot: Bot; reads: readonly Read[] }) {
  const { world } = useWorld();
  const { who } = useChatSwitches();
  const isAdmin = world.persona === "admin";
  const here = (world.chat?.suggested ?? []).filter(
    (one) => one.server === bot.server && (isAdmin || one.who === world.me),
  );
  const [first] = here;
  return who === "admins" || first === undefined ? null : isAdmin ? (
    <ToTake key={first.id} one={first} more={here.length - 1} bot={bot} reads={reads} />
  ) : (
    <p data-name="own-suggestion" className="mt-2 shrink-0 text-note text-muted-foreground">
      You suggested what lines like {here.length === 1 ? <Start one={first} /> : "these"} are. They
      look like that once an admin takes it.
    </p>
  );
}

const Start = ({ one }: { one: Suggested }) => (
  <code className="font-mono whitespace-pre-wrap">{one.rule.pattern}</code>
);

function ToTake({
  one,
  more,
  bot,
  reads,
}: {
  one: Suggested;
  more: number;
  bot: Bot;
  reads: readonly Read[];
}) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  // In a small window the chat has little height left: it takes one line there.
  const isSmall = useIsCompact();
  const allowed = useChatSwitches();
  const set = setOf(world, bot.server);
  const gives = one.brings ?? classOf(set, one.rule.gives);
  // As it was when the suggestion was first seen: a number that runs on says nothing more.
  const [last] = useState(() => lastLines(world, bot, reads));
  const many = useMemo(
    () => wouldCatch(last, reads, withDraft(set, one.rule, one.brings), one.rule, bot).lines.length,
    [last, reads, set, one, bot],
  );
  const answer = (takes: boolean) => {
    act({ type: "chat", step: { do: "answer", id: one.id, takes } });
    note(
      takes
        ? `Lines like that are “${gives?.name ?? ""}” now, the old ones too.`
        : "Declined. The lines stay as they are.",
    );
  };
  return (
    <section
      data-name="chat-suggestion"
      aria-label="A suggestion"
      style={isSmall ? { paddingBlock: "0.25rem" } : undefined}
      className="mt-2 flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1.5 surface-alert"
    >
      <p className="min-w-0 flex-1 basis-72">
        <span className="font-semibold">{one.who}</span> suggests:{" "}
        {isSmall ? null : "lines that begin with "}
        <Start one={one} /> {isSmall ? "is" : "are"}{" "}
        {gives === null ? null : (
          <span className="inline-flex align-bottom font-semibold">
            <ClassMark one={gives} allowed={allowed} />
          </span>
        )}
        <span className="text-note text-muted-foreground">
          {" "}
          {count(many)} of the last {count(last.length)}
          {isSmall ? "" : ` lines, ${whenOf(one.at)}`}
          {more === 0 ? "" : isSmall ? `, ${more} more` : `. ${more} more after this one`}
        </span>
      </p>
      <span className="flex gap-2">
        <Button data-name="take-suggestion" size="sm" onClick={() => answer(true)}>
          Accept
        </Button>
        <Button
          data-name="decline-suggestion"
          variant="outline"
          size="sm"
          onClick={() => answer(false)}
        >
          Decline
        </Button>
      </span>
    </section>
  );
}
