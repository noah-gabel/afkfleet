// One bot's page, the same in every option: who it is and how it is, what it does, what it has, and
// what's said around it. Two columns where its own width allows, one where it doesn't: it measures
// itself, so it fits beside a sidebar, a rail or the board's rows. Its real design is D4's.
import { GamepadIcon } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { useAlternative } from "../../frame/alternatives";
import { useControls, useManages } from "../../frame/rights";
import { useAppWindow, useIsCompact } from "../../frame/window";
import { useActivity } from "../activity";
import { capital, count, money } from "../format";
import { BotTile } from "../icons";
import { Moves } from "../motion/Moves";
import { Rolling } from "../motion/Rolling";
import { useComing } from "../motion/useComing";
import { PresetOff } from "../PresetOff";
import { PauseUpdates, useUpdates } from "../pause";
import { usePreset, useReads } from "../preset";
import { EventIcon } from "../screens/EventTimeline";
import { Badge, Button, cx, EditionMark, Panel, ScreenTitle, StatusLine } from "../ui";
import { wasAsked } from "../world/change";
import { dayName, sentence } from "../world/events";
import { isLost } from "../world/facts";
import { ACTION_IDS, serverNameOf, serverOf } from "../world/jobs";
import { nameOfPreset } from "../world/known";
import type { Bot, FleetEvent } from "../world/types";
import { isNotYet } from "../world/viewing";
import { useWorld } from "../world/world";
import { Chat } from "./Chat";
import { useShowsEdition } from "./edition";
import { Inventory } from "./Inventory";
import { JobCard } from "./JobCard";
import { LastPayout } from "./LastPayout";
import { PowerButton, RestartButton } from "./PowerButton";
import { accountProblem, Problem } from "./Problem";
import { QuickAction } from "./QuickAction";
import {
  isHere,
  isOnline,
  isUnfinished,
  NEVER_ONLINE,
  ONLY_ONLINE,
  stateOf,
  stateSince,
} from "./state";
import { Vitals } from "./Vitals";
import { useEventWords } from "./wording";

/** The page of `bot`: the open option's in D4, and the board in every other topic. */
export function BotPage({ bot }: { bot: Bot }) {
  const { act } = useWorld();
  const Page = useActivity()?.BotPage ?? BoardPage;
  // The prototype's bar makes things happen to the bot that's open.
  useEffect(() => {
    act({ type: "open", bot: bot.name });
    return () => act({ type: "open", bot: null });
  }, [act, bot.name]);
  return <Page bot={bot} />;
}

function BoardPage({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const activity = useActivity();
  const isCompact = useIsCompact();
  const inventoryFirst = useAlternative("inventory") && isCompact;
  const isNew = isUnfinished(bot);
  return (
    <div data-name="bot-page" className="@container/bot">
      <Moves className="flex flex-col gap-cards">
        <BotHeader bot={bot} />
        {activity?.setup === undefined ? null : <activity.setup.Game bot={bot} />}
        {/* In D3 a card shows its own problems only; the account's stands over them. */}
        {activity !== null && !isNew && accountProblem(bot, world) !== null ? (
          <Problem bot={bot} boxed />
        ) : null}
        {activity?.presets === undefined || isNew ? null : <activity.presets.News bot={bot} />}
        {activity?.setup !== undefined && isNew ? <activity.setup.NotYet bot={bot} /> : null}
        {/* Two columns where there's room, and one below it: then the second goes under the first. */}
        {isNew ? null : (
          <Moves name="bot-parts" className="grid gap-cards @min-[42rem]/bot:grid-cols-2">
            <Moves key="does" part="does" className="flex min-w-0 flex-col gap-cards">
              {activity === null ? (
                <>
                  <JobCard bot={bot} />
                  <QuickActions bot={bot} />
                </>
              ) : (
                <activity.Cards bot={bot} />
              )}
              <Has bot={bot} />
              {inventoryFirst ? null : <Inventory bot={bot} />}
            </Moves>
            <Said key="said" bot={bot}>
              {inventoryFirst ? <Inventory bot={bot} /> : null}
            </Said>
          </Moves>
        )}
      </Moves>
    </div>
  );
}

/** What's seen and said around it. The chat and the timeline stand still together, by one control. */
function Said({
  bot,
  children,
}: {
  bot: Bot;
  /** What stands over it. */
  children: ReactNode;
}) {
  const updates = useUpdates(bot, (event) => event.bot === bot.name);
  return (
    <Moves part="said" className="flex min-w-0 flex-col gap-cards">
      {children}
      <Panel name="live-view" title="Live view">
        <div className="flex h-32 items-center justify-center rounded-md border border-dashed border-input px-4 text-center text-muted-foreground">
          Live view, designed later (D7)
        </div>
      </Panel>
      <PauseUpdates paused={updates} className="px-1" />
      <Chat bot={bot} lines={updates.chat} clock={updates.clock} />
      <BotTimeline bot={bot} events={updates.events.slice(0, SHOWN)} />
    </Moves>
  );
}

/** Who it is, how it is and where it plays, with playing as it and Stop. */
export function BotHeader({
  bot,
  dense = false,
}: {
  bot: Bot;
  /** In two lines, where a small window has other things to show. */
  dense?: boolean;
}) {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const controls = useControls()(bot);
  const manages = useManages()(bot);
  const activity = useActivity();
  const PresetLine = activity?.presets?.Line;
  const setup = activity?.setup;
  /** Stop or Restart was pressed while somebody plays as it: whose game that ends is said first. */
  const [ends, setEnds] = useState<"stop" | "restart" | null>(null);
  const asks = (what: "stop" | "restart") => ({
    isOpen: ends === what,
    toggle: () => setEnds(ends === what ? null : what),
  });
  const isNew = isUnfinished(bot);
  const showsEdition = useShowsEdition();
  const { word, tone } = stateOf(bot, isLost(world));
  const whose = [stateSince(bot, world.clock), isNew ? "" : serverNameOf(bot)];
  return (
    <header
      data-name="bot-header"
      data-key="bot-header"
      className={cx(
        "flex flex-wrap items-center gap-x-3 gap-y-2 surface-card pad-card",
        dense && "py-2!",
      )}
    >
      <BotTile name={bot.name} colour={bot.tile} size={dense ? "md" : "lg"} />
      <div
        className={cx(
          "flex min-w-0 flex-1 basis-56",
          dense ? "flex-wrap items-center gap-x-3" : "flex-col gap-0.5",
        )}
      >
        <div className="flex flex-wrap items-center gap-2">
          <ScreenTitle className={dense ? "font-mono text-lg!" : "font-mono"}>
            {bot.name}
          </ScreenTitle>
          {!showsEdition ? null : activity?.bedrock === undefined ? (
            <EditionMark edition={bot.edition} />
          ) : (
            <activity.bedrock.Edition bot={bot} />
          )}
          {bot.sharedBy === null ? null : (
            <Badge>
              {bot.byRole
                ? `${bot.sharedBy}'s, you manage it as an Admin`
                : `Shared by ${bot.sharedBy}`}
            </Badge>
          )}
        </div>
        <div
          className={cx(
            "flex flex-wrap items-center gap-x-2 gap-y-0.5",
            // In D7 others come and go in it, and longer words would take a line of their own by themselves.
            dense && bot.gives === true && "basis-full",
          )}
        >
          <StatusLine tone={tone}>{word}</StatusLine>
          <span className="text-muted-foreground">
            {whose.filter((words) => words !== "").join(" · ")}
          </span>
        </div>
        {PresetLine === undefined || isNew ? null : <PresetLine bot={bot} />}
      </div>
      {isNew ? null : controls ? (
        <div className="flex flex-wrap gap-2">
          {setup === undefined ? (
            <Button
              data-name="take-over"
              variant="outline"
              onClick={() => note("Opens your Minecraft as this bot. Designed later (D7).")}
            >
              <GamepadIcon aria-hidden />
              Take over
            </Button>
          ) : manages || isNotYet(bot, world.view) ? (
            // Where nobody can play as it, it's said there: "Manage" wouldn't help.
            <setup.PlayAs bot={bot} />
          ) : bot.state === "taken" ? null : (
            <p
              data-name="play-needs-manage"
              className="max-w-52 self-center text-note text-muted-foreground"
            >
              To play as {bot.name} you need Manage. {whoCan(bot)} can give it to you.
            </p>
          )}
          <PowerButton bot={bot} asks={asks("stop")} />
          {world.view === null ? null : <RestartButton bot={bot} asks={asks("restart")} />}
        </div>
      ) : (
        <p data-name="only-view" className="max-w-60 text-note text-muted-foreground">
          You can see {world.view === null ? bot.name : `how ${bot.name} is`}, but not control it.{" "}
          {whoCan(bot)} can change that.
        </p>
      )}
      {setup !== undefined && ends !== null && controls && bot.state === "taken" ? (
        <setup.EndsGame key={ends} bot={bot} what={ends} onDone={() => setEnds(null)} />
      ) : null}
    </header>
  );
}

/** Who can give somebody a right on `bot`. */
const whoCan = ({ sharedBy }: Bot): string => sharedBy ?? "Its owner";

function QuickActions({ bot }: { bot: Bot }) {
  const server = serverOf(bot.server);
  if (!server.preset) {
    return (
      <Panel name="quick-actions" title="Quick actions">
        <p className="text-muted-foreground">
          They come with a server's preset, and {server.name} has none.
        </p>
      </Panel>
    );
  }
  return (
    <Panel name="quick-actions" title="Quick actions">
      {isHere(bot) ? (
        <Moves className="flex flex-wrap gap-2">
          {ACTION_IDS.map((action) => (
            <QuickAction
              key={action}
              action={action}
              target={bot.name}
              bots={[bot.name]}
              ofWhat={bot.name}
            />
          ))}
        </Moves>
      ) : (
        <p className="text-muted-foreground">{ONLY_ONLINE}</p>
      )}
    </Panel>
  );
}

/** Its health and hunger, and what the server's preset reads from the screen. */
function Has({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const preset = usePreset()(bot);
  const reads = useReads()(bot);
  const manages = useManages()(bot);
  const presetName = `${nameOfPreset(world, bot)} preset`;
  const moved = bot.turns?.moved ?? null;
  // For four real seconds: a sale or a payout is seen where the money is.
  const recent = moved !== null && world.clock - moved.at < 4 * world.speed ? moved.amount : null;
  // How much went out is for who manages the bot.
  const shown = manages || recent === null || recent > 0 ? recent : null;
  return (
    <Panel
      name="status"
      title="Status"
      aside={
        isOnline(bot) || bot.unseen === true ? null : (
          <span className="text-note text-muted-foreground">Last known</span>
        )
      }
    >
      <div className="flex flex-col gap-3">
        <Vitals bot={bot} />
        {bot.unseen === true ? (
          <p data-name="never-online" className="rule-t pt-2.5 text-muted-foreground">
            {NEVER_ONLINE}
          </p>
        ) : preset === "off" ? (
          <div className="rule-t pt-2.5">
            <PresetOff bot={bot} why="to see its balance and stars" />
          </div>
        ) : preset === "on" ? (
          <div className="flex flex-col gap-2 rule-t pt-2.5">
            <dl className="flex flex-wrap items-end gap-x-6 gap-y-2">
              {reads.balance ? (
                <div data-name="balance">
                  <dt className="text-note text-muted-foreground">Balance</dt>
                  <dd className="flex items-baseline gap-2 type-figure">
                    <Rolling value={bot.balance} own={wasAsked(world, [bot])} format={money} />
                    {shown === null ? null : <Moved amount={shown} />}
                  </dd>
                </div>
              ) : null}
              {reads.stars ? (
                <div data-name="stars">
                  <dt className="text-note text-muted-foreground">Stars</dt>
                  <dd className="type-figure">
                    <Rolling value={bot.stars} own={wasAsked(world, [bot])} format={count} />
                  </dd>
                </div>
              ) : null}
              {reads.balance || reads.stars ? null : (
                <p className="text-muted-foreground">It can't read a balance here.</p>
              )}
              <div className="ml-auto">
                <Badge>{presetName}</Badge>
              </div>
            </dl>
            {/* A job without a payout says nothing of one, not even of an old one. */}
            {bot.turns?.plan.tasks.some((task) => task.kind === "payout") === false ? null : (
              <LastPayout bot={bot} />
            )}
          </div>
        ) : (
          <p className="rule-t pt-2.5 text-muted-foreground">
            No balance or stars: {serverNameOf(bot)} has no preset that reads them.
          </p>
        )}
      </div>
    </Panel>
  );
}

/** What just came to a balance or left it, beside it for a moment. */
export function Moved({ amount }: { amount: number }) {
  const words = useComing<HTMLSpanElement>();
  return (
    <span
      ref={words}
      className={cx("text-note", amount > 0 ? "tone-success tone-word" : "text-muted-foreground")}
    >
      {amount > 0 ? "+" : "−"}
      {money(Math.abs(amount))}
    </span>
  );
}

/** How many of its events a bot's page has. */
export const SHOWN = 10;

/** What a bot did by itself, on its own page: `is back online` reads `Back online`. */
function ownPhrase(phrase: string): string {
  return capital(phrase.replace(/^(?:is|was) /, ""));
}

export function BotTimeline({ bot, events }: { bot: Bot; events: readonly FleetEvent[] }) {
  const More = useActivity()?.More;
  return (
    <Panel
      name="timeline"
      title="Timeline"
      {...(More === undefined ? {} : { aside: <More bot={bot} /> })}
    >
      <EventList events={events} />
    </Panel>
  );
}

/** The timeline's lines alone. */
export function EventList({ events }: { events: readonly FleetEvent[] }) {
  const { world } = useWorld();
  const words = useEventWords();
  return (
    <>
      {events.length === 0 ? <p className="text-muted-foreground">Nothing happened yet.</p> : null}
      <Moves as="ol" className="flex flex-col gap-1.5">
        {events.map((event) => (
          <li
            data-name="event"
            key={event.id}
            data-key={event.id}
            className="flex items-start gap-2"
          >
            <EventIcon kind={event.kind} />
            <span className="min-w-0 flex-1">
              {event.who === null ? ownPhrase(words(event)) : sentence(event)}
            </span>
            <span className="shrink-0 font-mono text-xs leading-5 text-muted-foreground">
              {event.day === 0 ? event.time : `${dayName(event.day, world.clock)}, ${event.time}`}
            </span>
          </li>
        ))}
      </Moves>
    </>
  );
}
