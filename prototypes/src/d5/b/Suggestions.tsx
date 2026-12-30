// Option B, where everybody may say what a line is: what somebody without the right suggested, under the lines
// it's about (as D9-7 does it for a payout's reply). It stands under the stream, so one that comes by itself
// moves no line. It's taken only from its sheet, which shows the lines it would catch and those it would change.
import { useMemo, useState } from "react";
import { whenOf } from "../../d3/a/Fault";
import { useChatSwitches } from "../../frame/chat";
import { useAppWindow, useIsCompact } from "../../frame/window";
import { Sheet } from "../../shared/Sheet";
import { Button } from "../../shared/ui";
import { classOf, inWords, type Read } from "../../shared/world/chatRules";
import { type Suggested, setOf } from "../../shared/world/room";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { withDraft, wouldCatch, wrongIn } from "../draft";
import { ClassMark } from "../looks";
import { useRawLines } from "../reads";
import { ForWhom, Problem, WouldCatch } from "../Would";

export function Suggestions({ bot, reads }: { bot: Bot; reads: readonly Read[] }) {
  const { world } = useWorld();
  const { who } = useChatSwitches();
  const isAdmin = world.persona === "admin";
  const here = (world.chat?.suggested ?? []).filter(
    (one) => one.server === bot.server && (isAdmin || one.who === world.me),
  );
  const [first] = here;
  return who === "admins" || first === undefined ? null : isAdmin ? (
    <ToLookAt key={first.id} one={first} more={here.length - 1} bot={bot} reads={reads} />
  ) : (
    <p data-name="own-suggestion" className="mt-2 shrink-0 text-note text-muted-foreground">
      You suggested what lines like {here.length === 1 ? <Start one={first} /> : "these"} are. They
      look like that once an admin takes it.
    </p>
  );
}

const Start = ({ one }: { one: Suggested }) => (
  <code className="font-mono whitespace-pre-wrap">{inWords(one.rule.pattern)}</code>
);

function ToLookAt({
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
  const { world } = useWorld();
  // In a small window the chat has little height left: it takes one line there.
  const isSmall = useIsCompact();
  const allowed = useChatSwitches();
  const [isOpen, setOpen] = useState(false);
  const gives = classOf(setOf(world, bot.server), one.rule.gives);
  return (
    <section
      data-name="chat-suggestion"
      aria-label="A suggestion"
      style={isSmall ? { paddingBlock: "0.25rem" } : undefined}
      className="mt-2 flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1.5 surface-alert"
    >
      <p className="min-w-0 flex-1 basis-72">
        <span className="font-semibold">{one.who}</span> suggests: lines that begin with{" "}
        <Start one={one} /> are{" "}
        {gives === null ? null : (
          <span className="inline-flex align-bottom font-semibold">
            <ClassMark one={gives} allowed={allowed} />
          </span>
        )}
        {more === 0 ? null : (
          <span className="text-note text-muted-foreground"> {more} more after this one</span>
        )}
      </p>
      <Button data-name="look-at-suggestion" size="sm" onClick={() => setOpen(true)}>
        Look at it
      </Button>
      {isOpen ? (
        <SuggestionSheet one={one} bot={bot} reads={reads} onClose={() => setOpen(false)} />
      ) : null}
    </section>
  );
}

function SuggestionSheet({
  one,
  bot,
  reads,
  onClose,
}: {
  one: Suggested;
  bot: Bot;
  reads: readonly Read[];
  onClose: () => void;
}) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const allowed = useChatSwitches();
  const set = setOf(world, bot.server);
  const gives = classOf(set, one.rule.gives);
  // As it was when the sheet opened: what's looked at stands still.
  const raw = useRawLines(bot);
  const [lines] = useState(raw);
  const [then] = useState(reads);
  const { name, edition } = bot;
  const would = useMemo(
    () => wouldCatch(lines, then, withDraft(set, one.rule, null), one.rule, { name, edition }),
    [lines, then, set, one, name, edition],
  );
  const problem = wrongIn(set, one.rule, then, name);
  const answer = (takes: boolean) => {
    act({ type: "chat", step: { do: "answer", id: one.id, takes } });
    onClose();
    note(
      takes
        ? `Lines like that are “${gives?.name ?? ""}” now, the old ones too.`
        : "Declined. The lines stay as they are.",
      "stream",
    );
  };
  return (
    <Sheet
      name="suggestion-sheet"
      title={`What ${one.who} suggests`}
      wide
      onClose={onClose}
      footer={
        <>
          <Button
            data-name="take-suggestion"
            disabled={problem !== null}
            onClick={() => answer(true)}
          >
            Accept
          </Button>
          <Button data-name="decline-suggestion" variant="outline" onClick={() => answer(false)}>
            Decline
          </Button>
          <ForWhom server={bot.server} />
        </>
      }
    >
      <p>
        Lines that begin with <Start one={one} /> are{" "}
        {gives === null ? null : (
          <span className="inline-flex align-bottom font-semibold">
            <ClassMark one={gives} allowed={allowed} />
          </span>
        )}
        <span className="text-note text-muted-foreground">, {whenOf(one.at)}</span>
      </p>
      <Problem>{problem}</Problem>
      <WouldCatch
        would={would}
        how={one.rule.how}
        of={then}
        bot={name}
        isWrong={problem !== null}
      />
    </Sheet>
  );
}
