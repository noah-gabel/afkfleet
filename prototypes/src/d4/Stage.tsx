// Option B, "The game's screen": the live view is the stage, and on it stands what the game has there, in
// the game's places: hearts and hunger over the hotbar at the foot, the sidebar's values at the right edge,
// the chat at the lower left. What the game doesn't have, the job and its actions, is in a strip above. All
// that has no place on a stage opens over it, one at a time, as the game opens its own screens over the
// world: the inventory, the chat with its history, the job with its settings, and the timeline.
import {
  BackpackIcon,
  HistoryIcon,
  type LucideIcon,
  MessageSquareIcon,
  WorkflowIcon,
  XIcon,
} from "lucide-react";
import { type ReactNode, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { QuickButtons } from "../d3/a/QuickActions";
import { useControls } from "../frame/rights";
import { useActivity } from "../shared/activity";
import { EventList, SHOWN } from "../shared/bot/BotPage";
import { ChatLines, ChatSay } from "../shared/bot/Chat";
import { isUnfinished } from "../shared/bot/state";
import { useChatWords } from "../shared/bot/wording";
import { countdown, plural } from "../shared/format";
import { Moves } from "../shared/motion/Moves";
import { useComing } from "../shared/motion/useComing";
import { PauseUpdates, useUpdates } from "../shared/pause";
import { Button, cx } from "../shared/ui";
import { serverNameOf } from "../shared/world/jobs";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Health } from "./Health";
import { Place } from "./Place";
import { Slots } from "./Slots";
import { JobLine, Top } from "./Top";
import { type BotTold, quietWords, useReadable, useSwitches, useTold } from "./told";
import { Values } from "./Values";
import { useView, ViewGround, ViewSwitch } from "./View";

/** What can open over the stage. */
type Over = "inventory" | "chat" | "job" | "timeline";
const OVER: Readonly<Record<Over, { name: string; icon: LucideIcon }>> = {
  inventory: { name: "Inventory", icon: BackpackIcon },
  chat: { name: "Chat", icon: MessageSquareIcon },
  job: { name: "Job", icon: WorkflowIcon },
  timeline: { name: "Timeline", icon: HistoryIcon },
};

export function Stage({ bot }: { bot: Bot }) {
  const told = useTold(bot);
  const [over, setOver] = useState<Over | null>(null);
  const view = useView(bot);
  const close = useCallback(() => setOver(null), []);
  if (isUnfinished(bot)) {
    return (
      <div data-name="bot-page">
        <Top bot={bot} told={told} dense />
      </div>
    );
  }
  const toggle = (what: Over) => setOver(over === what ? null : what);
  return (
    <div data-name="bot-page" className="flex min-h-full flex-col gap-cards">
      <Top bot={bot} told={told} dense />
      <Strip bot={bot} over={over} onOpen={toggle} />
      <div className="relative isolate min-h-80 flex-1 overflow-hidden rounded-xl">
        <section
          data-name="game-stage"
          aria-label={`${bot.name}'s screen`}
          inert={over !== null}
          className="dark isolate absolute inset-0"
        >
          <ViewGround on={view.on} />
          <OnStage bot={bot} told={told} view={view} onOpen={toggle} />
        </section>
        {over === null ? null : (
          <OverStage key={over} what={over} onClose={close}>
            <Opened what={over} bot={bot} told={told} />
          </OverStage>
        )}
      </div>
    </div>
  );
}

/** When the job does its next thing, where that can be told. */
function nextStep(bot: Bot, clock: number): string | null {
  const sells = bot.turns?.plan.tasks.find((task) => task.kind === "sell");
  if (bot.state !== "online" || bot.turns === null || sells === undefined) {
    return null;
  }
  const due = bot.turns.due[sells.key];
  if (sells.when.at === "full") {
    const free = bot.slots.filter((slot) => slot === null).length;
    return `Next: it sells once its bag is full, ${plural(free, "slot is", "slots are")} free`;
  }
  return due === undefined ? null : `Next: it sells in ${countdown(Math.max(0, due - clock))}`;
}

/** afkfleet's own things, which the game doesn't have. */
function Strip({
  bot,
  over,
  onOpen,
}: {
  bot: Bot;
  over: Over | null;
  onOpen: (what: Over) => void;
}) {
  const { world } = useWorld();
  const controls = useControls()(bot);
  const next = nextStep(bot, world.clock);
  return (
    <section
      data-name="job-strip"
      aria-label="Its job"
      className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-2 surface-card pad-card"
    >
      <div className="flex min-w-0 flex-1 basis-52 flex-col">
        <JobLine bot={bot} onOpen={() => onOpen("job")} expanded={over === "job"} />
        <span className="truncate text-note text-muted-foreground">
          {next ?? "Press the job for its settings"}
        </span>
      </div>
      {controls ? (
        <div data-name="quick-actions">
          <QuickButtons bot={bot} />
        </div>
      ) : null}
    </section>
  );
}

const ON_STAGE =
  "inline-flex h-8 items-center gap-1.5 rounded-md bg-stage-panel px-2.5 text-note font-semibold motion-fade hover:bg-stage-head";

function OnStage({
  bot,
  told,
  view,
  onOpen,
}: {
  bot: Bot;
  told: BotTold;
  view: ReturnType<typeof useView>;
  onOpen: (what: Over) => void;
}) {
  const never = told.quiet === "never-online";
  const ids = useReadable(bot, useSwitches().values);
  return (
    <div className="absolute inset-0 flex flex-col surface-stage p-2.5">
      <div className="flex flex-wrap items-start gap-1.5">
        <ViewSwitch view={view} onStage />
        <Place bot={bot} told={told} onStage />
        <button
          type="button"
          data-name="open-timeline"
          onClick={() => onOpen("timeline")}
          className={cx(ON_STAGE, "ml-auto h-7!")}
        >
          <HistoryIcon aria-hidden className="size-3.5" />
          Timeline
        </button>
      </div>
      <p className="mx-auto mt-3 w-max rounded-md bg-stage-panel px-2.5 py-1 text-note">
        {never ? quietWords(told.quiet, bot) : "Live view, designed later (D7)"}
      </p>
      <div className="flex min-h-0 flex-1 items-end justify-between gap-3 py-2">
        <LastLines bot={bot} />
        {never || ids?.length === 0 ? null : (
          <div
            data-name="stage-sidebar"
            className="max-w-56 min-w-40 shrink-0 self-center overflow-hidden rounded-md bg-stage-panel"
          >
            <p className="bg-stage-head px-2 py-0.5 text-center text-xs font-semibold">
              {serverNameOf(bot)}
            </p>
            <div className="py-1">
              <Values bot={bot} form="sidebar" />
            </div>
          </div>
        )}
      </div>
      <div className="grid grid-cols-[1fr_minmax(0,21rem)_1fr] items-end gap-2">
        <button
          type="button"
          data-name="open-chat"
          onClick={() => onOpen("chat")}
          className={cx(ON_STAGE, "justify-self-start")}
        >
          <MessageSquareIcon aria-hidden className="size-4" />
          Chat
        </button>
        <div className="flex flex-col gap-1.5 rounded-lg bg-stage-panel p-1.5">
          <Health bot={bot} told={told} nameless wide />
          <Slots bot={bot} told={told} only="hotbar" onStage />
        </div>
        <button
          type="button"
          data-name="open-inventory"
          onClick={() => onOpen("inventory")}
          className={cx(ON_STAGE, "justify-self-end")}
        >
          <BackpackIcon aria-hidden className="size-4" />
          Inventory
        </button>
      </div>
    </div>
  );
}

/** How many lines of the chat the stage has. */
const LINES = 4;

/** The chat's last lines, as the game has them: what's older is behind "Chat". */
function LastLines({ bot }: { bot: Bot }) {
  const words = useChatWords(bot);
  const lines = bot.chat.slice(-LINES);
  return (
    <ol
      data-name="stage-chat"
      aria-label="The chat's last lines"
      className="flex max-w-[26rem] min-w-0 flex-col items-start gap-px font-mono text-xs leading-4.5"
    >
      {lines.map((line) => (
        <li
          key={line.id}
          data-name="chat-line"
          className="line-clamp-2 max-w-full bg-stage-panel px-1.5 break-words"
        >
          {line.from === null ? (
            <span className="font-semibold">{words(line)}</span>
          ) : (
            <>
              {line.from}: {line.text}
            </>
          )}
        </li>
      ))}
    </ol>
  );
}

/** One of afkfleet's or the game's screens over the stage. Escape, its × and a press beside it close it. */
function OverStage({
  what,
  onClose,
  children,
}: {
  what: Over;
  onClose: () => void;
  children: ReactNode;
}) {
  const { name, icon: Icon } = OVER[what];
  const panel = useRef<HTMLElement>(null);
  const coming = useComing<HTMLDivElement>();
  // The focus goes in, and back to what opened it at the end.
  useLayoutEffect(() => {
    const opener = document.activeElement;
    panel.current?.focus({ preventScroll: true });
    return () => {
      requestAnimationFrame(() => {
        if (opener instanceof HTMLElement && document.activeElement === document.body) {
          opener.focus({ preventScroll: true });
        }
      });
    };
  }, []);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented) {
        event.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div data-name="over-stage" className="absolute inset-0 flex items-center justify-center p-2">
      {/* A press beside it. The keys have Escape and the ×. */}
      <button
        type="button"
        tabIndex={-1}
        aria-label={`Close ${name}`}
        data-name="beside-it"
        onClick={onClose}
        className="absolute inset-0 cursor-default surface-behind"
      />
      <div ref={coming} className="relative flex max-h-full min-h-0 w-full max-w-lg justify-center">
        <section
          ref={panel}
          tabIndex={-1}
          aria-label={name}
          data-name={`over-${what}`}
          className="flex max-h-full min-h-0 w-full flex-col surface-sheet m-0! outline-none"
        >
          <div className="flex shrink-0 items-center justify-between gap-3 px-3.5 pt-1.5 pb-0.5">
            <h2 className="flex items-center gap-2 type-section">
              <Icon aria-hidden className="size-4 text-muted-foreground" />
              {name}
            </h2>
            <Button
              data-name="close-over"
              variant="ghost"
              size="icon-sm"
              aria-label={`Close ${name}`}
              onClick={onClose}
            >
              <XIcon aria-hidden />
            </Button>
          </div>
          <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-3.5 pt-0.5 pb-1.5">
            {children}
          </div>
        </section>
      </div>
    </div>
  );
}

function Opened({ what, bot, told }: { what: Over; bot: Bot; told: BotTold }) {
  const { Cards, More } = useActivity() ?? {};
  const updates = useUpdates(bot, (event) => event.bot === bot.name);
  switch (what) {
    case "inventory":
      return (
        <div className="mx-auto w-full max-w-[26rem]">
          <Slots bot={bot} told={told} />
        </div>
      );
    case "chat":
      return (
        <>
          <ChatLines
            bot={bot}
            lines={updates.chat}
            clock={updates.clock}
            className="h-72 min-h-24 shrink"
          />
          <ChatSay bot={bot} />
          <PauseUpdates paused={updates} className="mt-1" />
        </>
      );
    case "job":
      return (
        <Moves className="flex flex-col gap-cards">
          {Cards === undefined ? null : <Cards bot={bot} />}
        </Moves>
      );
    case "timeline":
      return (
        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <PauseUpdates paused={updates} />
            {More === undefined ? null : <More bot={bot} />}
          </div>
          <div data-name="timeline" className="rule-t pt-2.5">
            <EventList events={updates.events.slice(0, SHOWN)} />
          </div>
        </div>
      );
  }
}
