// Option E, "Rail and list": the user's own idea, B's rail and D's list as one thing. The left
// column belongs to the bots: each with its head, and in a wide window also its name, its state and
// its job. In a narrow window, or when the person folds it, it's a rail of heads: the heads stay where
// they are, the names come and go beside them, and the page takes the room. "All bots" on top
// is the overview; everything else sits at the column's foot. With exactly one bot the app opens on
// that bot, otherwise on the overview, so nothing has to be remembered between visits.
import {
  ChevronsUpDownIcon,
  LayoutGridIcon,
  PanelLeftCloseIcon,
  PanelLeftOpenIcon,
  PlusIcon,
  TriangleAlertIcon,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useTip } from "../../frame/window";
import { useDoing } from "../../shared/activity";
import { Logo, Wordmark } from "../../shared/Brand";
import { BotPage } from "../../shared/bot/BotPage";
import { openProblem } from "../../shared/bot/Problem";
import { StateDot } from "../../shared/bot/StateDot";
import { STATE } from "../../shared/bot/state";
import { BotTile, HeadsContext } from "../../shared/icons";
import { Menu } from "../../shared/Menu";
import { Moves } from "../../shared/motion/Moves";
import { PlaceIcon } from "../../shared/PlaceIcon";
import { PlaceCount } from "../../shared/PlaceList";
import { LinkAccount } from "../../shared/screens/LinkAccount";
import { PlaceScreen } from "../../shared/screens/PlaceScreen";
import {
  type AdminPart,
  PLACE_NAMES,
  type Place,
  placesOf,
  type Shell,
  ShellContext,
  useShell,
} from "../../shared/shell";
import { BackButton, cx, StatusLine } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { Overview } from "../d/Overview";

type View =
  | { at: "home" }
  | { at: "bot"; name: string; from: Place | null }
  | { at: "place"; place: Place; part: AdminPart };

/** From this width of the window on, the column shows names by itself. */
const WIDE = 960;

export function Dock() {
  const { world } = useWorld();
  const [view, setView] = useState<View>(() => {
    const [only, ...others] = world.bots;
    return only !== undefined && others.length === 0
      ? { at: "bot", name: only.name, from: null }
      : { at: "home" };
  });
  const [linking, setLinking] = useState(false);
  // What the person chose with the fold button; until then the window's width decides.
  const [chosen, setChosen] = useState<boolean | null>(null);
  const frame = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(WIDE);
  useEffect(() => {
    const element = frame.current;
    if (element === null) {
      return;
    }
    const watch = new ResizeObserver(([entry]) => {
      if (entry !== undefined) {
        setWidth(entry.contentRect.width);
      }
    });
    watch.observe(element);
    return () => watch.disconnect();
  }, []);
  const open = chosen ?? width >= WIDE;
  const shell = useMemo<Shell>(
    () => ({
      openBot: (name) =>
        setView((now) => ({ at: "bot", name, from: now.at === "place" ? now.place : null })),
      openPlace: (place, part = "people") => setView({ at: "place", place, part }),
      openLink: () => setLinking(true),
    }),
    [],
  );
  const bot = view.at === "bot" ? world.bots.find((one) => one.name === view.name) : undefined;
  return (
    <HeadsContext value={true}>
      <ShellContext value={shell}>
        <div ref={frame} className="flex h-full">
          <Column
            view={view}
            open={open}
            onFold={() => setChosen(!open)}
            onHome={() => setView({ at: "home" })}
          />
          <main
            key={view.at === "home" ? "home" : view.at === "bot" ? `bot ${view.name}` : view.place}
            className="min-w-0 flex-1 overflow-y-auto p-4"
          >
            {view.at === "place" ? (
              <div className="mx-auto max-w-3xl">
                <PlaceScreen place={view.place} part={view.part} />
              </div>
            ) : view.at === "bot" && bot !== undefined ? (
              <div className="flex flex-col gap-2">
                {view.from === null ? null : (
                  <BackButton
                    to={PLACE_NAMES[view.from]}
                    onClick={() => shell.openPlace(view.from ?? "accounts")}
                  />
                )}
                <BotPage bot={bot} />
              </div>
            ) : (
              <Overview />
            )}
          </main>
        </div>
        {linking ? (
          <LinkAccount onClose={() => setLinking(false)} onLinked={() => setView({ at: "home" })} />
        ) : null}
      </ShellContext>
    </HeadsContext>
  );
}

const ROW =
  "relative flex w-full shrink-0 items-center gap-2.5 overflow-hidden rounded-lg text-left motion-fade hover:bg-accent aria-[current=page]:bg-here aria-[current=page]:text-chosen";
/** What stands beside a head or an icon: there only while the column has room for it. */
const NAME =
  "min-w-0 flex-1 motion-name whitespace-nowrap group-data-[open=false]/column:invisible group-data-[open=false]/column:opacity-0";
/** The same for a mark on a corner of the head, which is there only while the names aren't. */
const CORNER =
  "motion-name group-data-[open=true]/column:invisible group-data-[open=true]/column:opacity-0";

function Column({
  view,
  open,
  onFold,
  onHome,
}: {
  view: View;
  open: boolean;
  onFold: () => void;
  onHome: () => void;
}) {
  const { world } = useWorld();
  const { openBot, openLink, openPlace } = useShell();
  const tip = useTip();
  const places = placesOf(world.persona).filter(
    (place) => place !== "profile" && place !== "connection",
  );
  const place = view.at === "place" ? view.place : view.at === "bot" ? view.from : null;
  // Who needs their person stands first, among their own and among the shared ones.
  const needs = (bot: Bot) => (openProblem(bot, world) === null ? 1 : 0);
  const sorted = world.bots.toSorted((one, other) => needs(one) - needs(other));
  const own = sorted.filter((bot) => bot.sharedBy === null);
  const shared = sorted.filter((bot) => bot.sharedBy !== null);
  const online = world.bots.filter((bot) => bot.state === "online").length;
  const needy = world.bots.filter((bot) => openProblem(bot, world) !== null).length;
  return (
    <aside
      data-name="column"
      data-open={open}
      className={cx(
        "group/column flex shrink-0 flex-col gap-2 overflow-hidden surface-column p-1 pt-2 control-size motion-fold",
        open ? "w-52" : "w-14",
      )}
    >
      <div className={cx("relative shrink-0 motion-fold", open ? "h-9" : "h-16")}>
        <span className="absolute top-0 left-0 flex h-9 w-full items-center gap-2 pl-3">
          <Logo />
          <span className={cx(NAME, "text-base tracking-tight")}>
            <Wordmark />
          </span>
        </span>
        <button
          type="button"
          data-name="column-fold"
          aria-label={open ? "Show only the heads" : "Show the bots' names"}
          onClick={onFold}
          className={cx(
            "absolute rounded-md p-1.5 text-muted-foreground motion-fold hover:bg-accent",
            open ? "top-1 right-1" : "top-9 right-2.5",
          )}
          {...tip(open ? "Show only the heads" : "Show the bots' names")}
        >
          {open ? (
            <PanelLeftCloseIcon aria-hidden className="size-4" />
          ) : (
            <PanelLeftOpenIcon aria-hidden className="size-4" />
          )}
        </button>
      </div>
      <nav
        aria-label="Bots"
        className="-m-1 flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto p-1"
      >
        {world.bots.length === 0 ? null : (
          <button
            type="button"
            data-name="all-bots"
            aria-current={view.at === "home" ? "page" : undefined}
            aria-label={`All bots, ${online} of ${world.bots.length} online${needy > 0 ? `, ${needy} need you` : ""}`}
            onClick={onHome}
            className={cx(ROW, "p-1.5")}
            {...(open ? {} : tip(`All bots, ${online} of ${world.bots.length} online`))}
          >
            <span className="relative inline-flex size-9 shrink-0 items-center justify-center rounded-lg border control-plain">
              <LayoutGridIcon aria-hidden className="size-4.5" />
              {needy > 0 ? <NeedsYou /> : null}
            </span>
            <span className={cx(NAME, "flex flex-col")}>
              <span className="font-semibold">All bots</span>
              <span className="text-note text-muted-foreground">
                {online} of {world.bots.length} online
              </span>
            </span>
            {needy > 0 ? <NeedsYouBeside /> : null}
          </button>
        )}
        <Moves as="ul" className="flex flex-col gap-1">
          {[...own, ...shared].map((bot, at) => (
            <li key={bot.name} data-key={bot.name}>
              {at === own.length && own.length > 0 ? (
                // A line under the heads, a heading beside the names, in the same room.
                <span className="relative flex h-5 items-center px-1.5">
                  <span aria-hidden="true" className={cx(CORNER, "absolute inset-x-2 border-t")} />
                  <span className={cx(NAME, "text-mark text-muted-foreground")}>
                    Shared with you
                  </span>
                </span>
              ) : null}
              <BotRow
                bot={bot}
                open={open}
                current={view.at === "bot" && view.name === bot.name}
                onOpen={() => openBot(bot.name)}
              />
            </li>
          ))}
        </Moves>
        <button
          type="button"
          data-name="add-bot"
          aria-label="Add a bot"
          onClick={openLink}
          className={cx(ROW, "p-1.5 text-muted-foreground")}
          {...(open ? {} : tip("Add a bot"))}
        >
          <span className="inline-flex size-9 shrink-0 items-center justify-center rounded-lg border border-dashed">
            <PlusIcon aria-hidden className="size-4" />
          </span>
          <span className={NAME}>Add a bot</span>
        </button>
      </nav>
      <nav aria-label="Everything else" className="flex shrink-0 flex-col gap-0.5 border-t pt-2">
        {places.map((one) => (
          <button
            key={one}
            type="button"
            data-name={`nav-${one}`}
            aria-current={place === one ? "page" : undefined}
            aria-label={PLACE_NAMES[one]}
            onClick={() => openPlace(one)}
            className={cx(ROW, "gap-4 py-1.5 pl-4")}
            {...(open ? {} : tip(PLACE_NAMES[one]))}
          >
            <PlaceIcon place={one} />
            <span className={NAME}>{PLACE_NAMES[one]}</span>
            <span
              className={cx(
                "absolute motion-fold",
                // Beside the name, or on the icon's corner.
                open ? "top-1/2 right-2 -translate-y-1/2" : "top-0 right-0.5",
              )}
            >
              <PlaceCount place={one} />
            </span>
          </button>
        ))}
        <User place={view.at === "place" ? view.place : null} />
      </nav>
    </aside>
  );
}

/** The mark of a bot that needs its person, on a head's corner. */
function NeedsYou() {
  return (
    <span
      data-name="needs-you"
      className={cx(
        CORNER,
        "absolute -top-1 -right-1 inline-flex size-4 items-center justify-center rounded-full bg-background",
      )}
    >
      <TriangleAlertIcon aria-hidden className="size-3 text-warning" />
    </span>
  );
}

/** The same at a row's end, beside the names. */
function NeedsYouBeside() {
  return (
    <TriangleAlertIcon aria-hidden className={cx(NAME, "mr-1 size-4 flex-none text-warning")} />
  );
}

function BotRow({
  bot,
  open,
  current,
  onOpen,
}: {
  bot: Bot;
  open: boolean;
  current: boolean;
  onOpen: () => void;
}) {
  const { world } = useWorld();
  const doing = useDoing(bot);
  const tip = useTip();
  const needsYou = openProblem(bot, world) !== null;
  const { word, tone } = STATE[bot.state];
  const said = `${bot.name}, ${word}${needsYou ? ", needs you" : ""}`;
  return (
    <button
      type="button"
      data-name="bot-row"
      aria-current={current ? "page" : undefined}
      aria-label={said}
      onClick={onOpen}
      className={cx(ROW, "p-1.5")}
      {...(open ? {} : tip(said))}
    >
      <span className="relative inline-flex shrink-0">
        <BotTile name={bot.name} colour={bot.tile} />
        <StateDot state={bot.state} />
        {needsYou ? <NeedsYou /> : null}
      </span>
      <span className={cx(NAME, "flex flex-col gap-0.5")}>
        <span className="truncate font-mono text-note font-semibold">{bot.name}</span>
        <span className="flex items-center gap-1.5 truncate text-xs text-muted-foreground">
          <StatusLine tone={tone} bare>
            {word}
          </StatusLine>
          <span className="truncate">{doing.short}</span>
        </span>
      </span>
      {needsYou ? <NeedsYouBeside /> : null}
    </button>
  );
}

/** The person's name, which opens their Profile and the Connection. */
function User({ place }: { place: Place | null }) {
  const { world } = useWorld();
  const { openPlace } = useShell();
  const own: readonly Place[] = ["profile", "connection"];
  return (
    <Menu
      name="user-menu"
      label={`${world.me}: Profile and Connection`}
      side="above"
      items={own.map((one) => ({
        key: one,
        label: (
          <>
            <PlaceIcon place={one} />
            {PLACE_NAMES[one]}
          </>
        ),
        current: place === one,
        onChoose: () => openPlace(one),
      }))}
      triggerClassName="relative mt-1 flex h-9 w-full items-center gap-2 overflow-hidden rounded-lg border control-plain px-3 text-left motion-fade"
      trigger={
        <>
          <span
            aria-hidden="true"
            className={cx(
              CORNER,
              "absolute inset-0 flex items-center justify-center font-mono text-xs font-semibold uppercase",
            )}
          >
            {world.me.slice(0, 2)}
          </span>
          <span className={cx(NAME, "truncate font-semibold")}>{world.me}</span>
          <ChevronsUpDownIcon
            aria-hidden
            className={cx(NAME, "size-3.5 flex-none text-muted-foreground")}
          />
        </>
      }
    />
  );
}
