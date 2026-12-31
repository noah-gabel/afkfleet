// Option C, "One glance, then rooms": a band that never scrolls away answers whether the bot is all right,
// what it has and what it does. Under it are four rooms, one in sight at a time, each with all the height
// there is: the job, the inventory, the chat and the live view. A room's name carries a mark once
// something happened in it while it was closed.
import { type KeyboardEvent, type ReactNode, useId, useState } from "react";
import { ROOM_IDS, type RoomId, useRoom } from "../frame/page";
import { useIsCompact } from "../frame/window";
import { useActivity } from "../shared/activity";
import { BotTimeline, SHOWN } from "../shared/bot/BotPage";
import { ChatLines, ChatSay } from "../shared/bot/Chat";
import { isUnfinished } from "../shared/bot/state";
import { Moves } from "../shared/motion/Moves";
import { PauseUpdates, useUpdates } from "../shared/pause";
import { cx } from "../shared/ui";
import { isLost } from "../shared/world/facts";
import type { Bot, World } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Health, NotOnline } from "./Health";
import { Place } from "./Place";
import { Slots } from "./Slots";
import { JobLine, Top } from "./Top";
import { type BotTold, useTold } from "./told";
import { Values } from "./Values";
import { useView, ViewFrame, ViewSwitch } from "./View";

const NAMES: Readonly<Record<RoomId, string>> = {
  job: "Job",
  inventory: "Inventory",
  chat: "Chat",
  view: "Live view",
};

export function Rooms({ bot }: { bot: Bot }) {
  const told = useTold(bot);
  if (isUnfinished(bot)) {
    return (
      <div data-name="bot-page">
        <Top bot={bot} told={told} dense />
      </div>
    );
  }
  return (
    <div data-name="bot-page" className="@container/bot flex h-full min-h-0 flex-col gap-parts">
      <Top bot={bot} told={told} dense />
      <Glance bot={bot} told={told} />
      <Inside bot={bot} told={told} />
    </div>
  );
}

/** The band: in a wide window in one row, in a small one the values take a row of their own. */
function Glance({ bot, told }: { bot: Bot; told: BotTold }) {
  const [room, setRoom] = useRoom();
  const isSmall = useActivity()?.isBandSmallInChat === true && room === "chat";
  const [isWhole, setWhole] = useState(false);
  if (isSmall && !isWhole && !told.isHidden) {
    return (
      <section
        data-name="glance"
        data-small
        aria-label="At a glance"
        className="flex shrink-0 flex-wrap items-baseline justify-between gap-x-4 gap-y-1 surface-card px-[calc(var(--spacing)*var(--card-steps))] py-2"
      >
        <span data-name="glance-balance" className="min-w-0">
          <Values bot={bot} form="line" />
        </span>
        <button
          type="button"
          data-name="glance-whole"
          onClick={() => setWhole(true)}
          className="shrink-0 text-note text-muted-foreground underline underline-offset-4 hover:text-foreground"
        >
          Health, hotbar and job
        </button>
      </section>
    );
  }
  if (told.isHidden) {
    return (
      <section
        data-name="glance"
        aria-label="At a glance"
        className="flex shrink-0 flex-col gap-2 surface-card pad-card"
      >
        <NotOnline bot={bot} told={told} />
        <JobLine bot={bot} onOpen={room === "job" ? null : () => setRoom("job")} />
      </section>
    );
  }
  return (
    <section
      data-name="glance"
      aria-label="At a glance"
      // What's dragged out of its hotbar goes over the room below it.
      className="relative flex shrink-0 flex-col gap-2 surface-card pad-card has-data-held:z-10"
    >
      <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
        <Health bot={bot} told={told} />
        <div className="w-80 max-w-full">
          <Slots bot={bot} told={told} only="hotbar" />
        </div>
      </div>
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 empty:hidden">
        <span data-name="glance-balance" className="min-w-0">
          <Values bot={bot} form="line" />
        </span>
        <Place bot={bot} told={told} />
        {isSmall ? (
          <button
            type="button"
            data-name="glance-small"
            onClick={() => setWhole(false)}
            className="shrink-0 text-note text-muted-foreground underline underline-offset-4 hover:text-foreground"
          >
            Show less
          </button>
        ) : null}
      </div>
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 rule-t pt-2">
        <JobLine
          bot={bot}
          onOpen={room === "job" ? null : () => setRoom("job")}
          className="flex-1 basis-72"
        />
        {told.quiet === "offline" ? (
          <span className="text-note text-muted-foreground">
            Last known, from when it was online
          </span>
        ) : null}
      </div>
    </section>
  );
}

/**
 * What tells whether something new happened in each room. What goes on all the time is nothing new, or every
 * mark would always be there: not an hour's sales that go on, not what players say to each other, and not how
 * many there are of an item, only that there's a new kind of thing or one is gone.
 */
function newsOf({ events }: World, bot: Bot, { slots }: BotTold): Readonly<Record<RoomId, string>> {
  const event = events.find((one) => one.bot === bot.name && one.sums === undefined);
  const line = bot.chat.findLast(
    (one) =>
      (one.from === null && one.many === undefined) ||
      (one.from !== null && one.from !== bot.name && one.text.includes(bot.name)),
  );
  const kinds = new Set(slots.flatMap(({ item }) => (item === null ? [] : [item.name])));
  return {
    job: String(event?.id ?? ""),
    chat: String(line?.id ?? ""),
    inventory: [...kinds].sort().join(),
    view: "",
  };
}

const idOf = (base: string, room: RoomId, what: "tab" | "room") => `${base}-${what}-${room}`;

function Inside({ bot, told }: { bot: Bot; told: BotTold }) {
  const { world } = useWorld();
  const ChatNews = useActivity()?.ChatNews;
  const base = useId();
  const [room, setRoom] = useRoom();
  const news = newsOf(world, bot, told);
  const [seen, setSeen] = useState(news);
  if (seen[room] !== news[room]) {
    setSeen({ ...seen, [room]: news[room] });
  }
  const onKeyDown = (event: KeyboardEvent) => {
    const at = ROOM_IDS.indexOf(room);
    const step =
      event.key === "ArrowRight"
        ? at + 1
        : event.key === "ArrowLeft"
          ? at - 1
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? ROOM_IDS.length - 1
              : null;
    const next = step === null ? undefined : ROOM_IDS.at(step % ROOM_IDS.length);
    if (next !== undefined) {
      event.preventDefault();
      setRoom(next);
      document.getElementById(idOf(base, next, "tab"))?.focus();
    }
  };
  return (
    <>
      <div
        role="tablist"
        aria-label={`Rooms of ${bot.name}`}
        data-name="rooms"
        onKeyDown={onKeyDown}
        className="flex shrink-0 self-start segment-box p-0.5"
      >
        {ROOM_IDS.map((id) => {
          // That nothing is known of what it carries is said above the rooms, and nothing new in there.
          const isKnown = id !== "inventory" || told.slots.some(({ is }) => is !== "never");
          const isNew = id !== room && isKnown && seen[id] !== news[id];
          return (
            <button
              key={id}
              type="button"
              role="tab"
              id={idOf(base, id, "tab")}
              data-name={`room-${id}`}
              aria-selected={id === room}
              aria-controls={idOf(base, id, "room")}
              tabIndex={id === room ? 0 : -1}
              onClick={() => setRoom(id)}
              className="relative h-7.5 segment px-3.5 font-semibold whitespace-nowrap text-muted-foreground hover:text-foreground"
            >
              {NAMES[id]}
              {id === "chat" && ChatNews !== undefined ? (
                <ChatNews bot={bot} isOpen={id === room} />
              ) : isNew ? (
                <span
                  data-name="room-news"
                  className="absolute top-1 right-1 size-2 rounded-full bg-count"
                >
                  <span className="sr-only">, something new</span>
                </span>
              ) : null}
            </button>
          );
        })}
      </div>
      <div
        key={room}
        role="tabpanel"
        id={idOf(base, room, "room")}
        aria-labelledby={idOf(base, room, "tab")}
        data-name={`in-${room}`}
        className="flex min-h-44 flex-1 flex-col"
      >
        <Room room={room} bot={bot} told={told} />
      </div>
    </>
  );
}

function Room({ room, bot, told }: { room: RoomId; bot: Bot; told: BotTold }) {
  const { Cards, Chat, View } = useActivity() ?? {};
  const { world } = useWorld();
  const isCompact = useIsCompact();
  const updates = useUpdates(bot, (event) => event.bot === bot.name);
  switch (room) {
    case "job":
      return (
        <Scrolls>
          <div className="grid gap-cards @min-[42rem]/bot:grid-cols-2">
            <Moves
              as="fieldset"
              disabled={isLost(world)}
              className="flex min-w-0 flex-col gap-cards"
            >
              {Cards === undefined ? null : <Cards bot={bot} />}
            </Moves>
            <Moves className="flex min-w-0 flex-col gap-cards">
              <PauseUpdates paused={updates} className="px-1" />
              <BotTimeline bot={bot} events={updates.events.slice(0, SHOWN)} />
            </Moves>
          </div>
        </Scrolls>
      );
    case "inventory":
      return (
        <Scrolls>
          <section aria-label="Inventory" data-name="inventory" className="surface-card pad-card">
            {told.isHidden ? (
              <NotOnline bot={bot} told={told} />
            ) : (
              <Slots
                bot={bot}
                told={told}
                large={!isCompact}
                beside={(details, line) => <Beside line={line}>{details}</Beside>}
              />
            )}
          </section>
        </Scrolls>
      );
    case "chat":
      return Chat !== undefined ? (
        <Chat bot={bot} />
      ) : (
        // The room's name says what it is: its height is the lines'.
        <section
          data-name="chat"
          aria-label="Chat"
          className="flex min-h-0 flex-1 flex-col surface-card pad-card"
        >
          <ChatLines
            bot={bot}
            lines={updates.chat}
            clock={updates.clock}
            className="min-h-0 flex-1"
          />
          <ChatSay bot={bot} />
          <PauseUpdates paused={updates} className="mt-2 shrink-0" />
        </section>
      );
    case "view":
      return View !== undefined ? <View bot={bot} /> : <ViewRoom bot={bot} />;
  }
}

/**
 * Beside the grid, the item that's pointed at, and under it how a move goes. It keeps its room, so nothing
 * moves as the pointer goes by.
 */
function Beside({ line, children }: { line: ReactNode; children: ReactNode }) {
  return (
    <aside
      data-name="item-beside"
      aria-label="The item"
      className="flex min-h-32 min-w-44 flex-1 flex-col justify-between gap-3 self-stretch border-l pl-4"
    >
      {children ?? (
        <p className="text-note text-muted-foreground">
          Point at an item, or go to it with the arrows, and this says what it is.
        </p>
      )}
      {line}
    </aside>
  );
}

function ViewRoom({ bot }: { bot: Bot }) {
  const view = useView(bot);
  return (
    <section
      data-name="live-view"
      aria-label="Live view"
      className="flex min-h-0 flex-1 flex-col gap-2 surface-card pad-card"
    >
      <ViewSwitch view={view} />
      {view.needs === null ? <ViewFrame on={view.on} className="min-h-0 flex-1" /> : null}
    </section>
  );
}

/** A room that's longer than its place scrolls by itself, and the band stays. */
function Scrolls({ children }: { children: ReactNode }) {
  return (
    <div className={cx("-mx-4 -my-1.5 min-h-0 flex-1 overflow-y-auto px-4 py-1.5")}>{children}</div>
  );
}
