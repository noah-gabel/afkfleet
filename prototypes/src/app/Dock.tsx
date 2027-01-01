// The app's shell (D1), "Rail and list". The left
// column belongs to the bots: each with its head, and in a wide window also its name, its state and
// its job. In a narrow window, or when the person folds it, it's a rail of heads: the heads stay where
// they are, the names come and go beside them, and the page takes the room at once. "All bots" on top
// is the overview; everything else sits at the column's foot. With exactly one bot the app opens on
// that bot, otherwise on the overview, so nothing has to be remembered between visits. One row over the
// content holds the way back, as in the app today: it keeps its height with nothing to go back to, so a
// screen's heading is at the same place on every screen, and it never scrolls away.
import {
  ArrowLeftIcon,
  ChevronsUpDownIcon,
  LayoutGridIcon,
  PanelLeftCloseIcon,
  PanelLeftOpenIcon,
  PlusIcon,
  TriangleAlertIcon,
} from "lucide-react";
import {
  type CSSProperties,
  type ReactNode,
  type RefObject,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useData } from "../frame/data";
import { useAppWindow, useTip } from "../frame/window";
import { useActivity, useDoing } from "../shared/activity";
import { Logo, Wordmark } from "../shared/Brand";
import { openProblem } from "../shared/bot/Problem";
import { StateDot } from "../shared/bot/StateDot";
import { isOnline, isUnfinished, stateOf } from "../shared/bot/state";
import { BotTile, HeadsContext } from "../shared/icons";
import { Menu } from "../shared/Menu";
import { Moves } from "../shared/motion/Moves";
import { useFold } from "../shared/motion/useFold";
import { NeedsYou, OrderOffer, useOrder, useStillness } from "../shared/order";
import { PlaceCount } from "../shared/PlaceCount";
import { PlaceIcon } from "../shared/PlaceIcon";
import { PlaceScreen } from "../shared/screens/PlaceScreen";
import {
  type AdminPart,
  KeptContext,
  PLACE_NAMES,
  type Place,
  placesOf,
  type Shell,
  ShellContext,
  useShell,
} from "../shared/shell";
import { Button, cx, OffContext, StatusLine } from "../shared/ui";
import { isLost } from "../shared/world/facts";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { FleetNotice } from "../today/FleetNotice";
import { UpdateRow } from "../today/Update";
import { Overview } from "./Overview";
import { useBack } from "./useBack";
import { BotLoads, ColumnLoads, Failed, HomeLoads, PlaceLoads } from "./Waits";

type View =
  | { at: "home" }
  | { at: "bot"; name: string }
  /** `sub`: what's open of the Workshop's scripts, of the screens under Servers or of Admin's machines. */
  | { at: "place"; place: Place; part: AdminPart; sub: string | null };

const HOME: View = { at: "home" };

/** What tells one screen from another. */
function keyOf(view: View): string {
  switch (view.at) {
    case "home":
      return "home";
    case "bot":
      return `bot ${view.name}`;
    case "place":
      return `${view.place} ${view.place === "admin" ? view.part : ""} ${view.sub ?? ""}`;
  }
}
/** What the screen is called before anything of it is there. */
const titleOf = (view: View): string =>
  view.at === "home" ? "Bots" : view.at === "bot" ? view.name : PLACE_NAMES[view.place];
const isSame = (one: View, other: View) => keyOf(one) === keyOf(other);

/** From this width of the window on, the column shows names by itself. */
const WIDE = 960;

export function Dock() {
  const { world } = useWorld();
  const { BotPage, presets, setup } = useActivity();
  const frame = useRef<HTMLDivElement>(null);
  const page = useRef<HTMLDivElement>(null);
  const { step, go, goBack, canGoBack } = useBack<View>(
    () => {
      const [only, ...others] = world.bots;
      return only !== undefined && others.length === 0 && !setup.opensHome(world)
        ? { at: "bot", name: only.name }
        : HOME;
    },
    {
      page,
      same: isSame,
      isGone: (one) =>
        one.at === "bot"
          ? !world.bots.some(({ name }) => name === one.name)
          : one.at === "place" && one.place === "servers" && presets.isGone(world, one.sub),
    },
  );
  const view = step?.view ?? HOME;
  const data = useData();
  const lost = isLost(world);
  const { note } = useAppWindow();
  /** The bot that's being added or gone on with; `bot` is null for a new one. */
  const [adding, setAdding] = useState<{ bot: string | null } | null>(null);
  // What the person chose with the fold button; until then the window's width decides.
  const [chosen, setChosen] = useState<boolean | null>(null);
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
      openBot: (name) => go({ at: "bot", name }),
      openPlace: (place, part = "people") => go({ at: "place", place, part, sub: null }),
      openScript: (sub) => go({ at: "place", place: "workshop", part: "people", sub }),
      openMachine: (sub) => go({ at: "place", place: "admin", part: "machines", sub }),
      openServer: (sub, instead) =>
        go({ at: "place", place: "servers", part: "people", sub }, instead),
      openLink: () =>
        lost ? note("Only with a connection to the fleet.") : setAdding({ bot: null }),
      openSetup: (name) => setAdding({ bot: name }),
    }),
    [go, lost, note],
  );
  const bot = view.at === "bot" ? world.bots.find((one) => one.name === view.name) : undefined;
  // As wide as its lines can be read and no wider: a list ends sooner than a page of cards.
  const isWide = view.at !== "place" || (view.place === "workshop" && view.sub !== null);
  const reach = isWide ? "max-w-[98rem]" : "max-w-[calc(52rem+2rem)]";
  return (
    <HeadsContext value={true}>
      <ShellContext value={shell}>
        <div ref={frame} className="flex h-full">
          <Column
            view={view}
            page={page}
            open={open}
            onFold={() => setChosen(!open)}
            onHome={() => go(HOME)}
          />
          <div ref={page} className="flex min-w-0 flex-1 flex-col">
            <div
              data-name="back-row"
              className={cx("mx-auto flex h-[40px] w-full shrink-0 items-center px-4", reach)}
            >
              {canGoBack ? (
                <Button data-name="back" variant="ghost" size="sm" onClick={goBack}>
                  <ArrowLeftIcon aria-hidden />
                  Back
                </Button>
              ) : null}
            </div>
            <div className={cx("mx-auto w-full px-4 pb-3 empty:hidden", reach)}>
              <FleetNotice isAtConnection={view.at === "place" && view.place === "connection"} />
            </div>
            <main
              key={
                view.at === "place" && view.place === "admin"
                  ? `admin ${view.sub ?? ""}`
                  : keyOf(view)
              }
              className="relative min-h-0 flex-1 overflow-y-auto p-4 pt-1 -outline-offset-2"
            >
              <KeptContext value={step?.kept ?? null}>
                <div className={cx("mx-auto", reach, view.at === "bot" && "h-full")}>
                  {data.is === "failed" ? (
                    <Failed title={titleOf(view)} />
                  ) : data.is === "loading" ? (
                    view.at === "home" ? (
                      <HomeLoads />
                    ) : view.at === "bot" ? (
                      <BotLoads bot={view.name} />
                    ) : (
                      <PlaceLoads title={titleOf(view)} />
                    )
                  ) : view.at === "place" ? (
                    <OffContext
                      value={lost && view.place !== "connection" && view.place !== "profile"}
                    >
                      <PlaceScreen place={view.place} part={view.part} sub={view.sub} />
                    </OffContext>
                  ) : bot !== undefined ? (
                    <OpenBot bot={bot}>
                      <BotPage bot={bot} />
                    </OpenBot>
                  ) : (
                    <Overview />
                  )}
                </div>
              </KeptContext>
            </main>
          </div>
        </div>
        {adding === null ? null : (
          <setup.AddBot
            bot={adding.bot}
            onClose={() => setAdding(null)}
            onStarted={(name) => {
              setAdding(null);
              // From the overview the person goes on there: its card says what comes next.
              if (view.at !== "home") {
                go({ at: "bot", name });
              }
            }}
          />
        )}
      </ShellContext>
    </HeadsContext>
  );
}

/** The bot whose page is open is the one the prototype's bar makes things happen to. */
function OpenBot({ bot: { name }, children }: { bot: Bot; children: ReactNode }) {
  const { act } = useWorld();
  useEffect(() => {
    act({ type: "open", bot: name });
    return () => act({ type: "open", bot: null });
  }, [act, name]);
  return children;
}

const ROW =
  "relative flex w-full shrink-0 items-center gap-2.5 overflow-hidden rounded-lg text-left motion-fade hover:bg-accent aria-[current=page]:bg-here aria-[current=page]:text-chosen";
/** What stands beside a head or an icon: there only while the column has room for it. */
const NAME = "min-w-0 flex-1 fold-name whitespace-nowrap";
/** The same for a mark on a corner of the head, which is there only while the names aren't. */
const CORNER = "fold-corner";

function Column({
  view,
  page,
  open,
  onFold,
  onHome,
}: {
  view: View;
  /** What's beside the column. */
  page: RefObject<HTMLElement | null>;
  open: boolean;
  onFold: () => void;
  onHome: () => void;
}) {
  const { world } = useWorld();
  const { openBot, openLink, openPlace } = useShell();
  const column = useRef<HTMLElement>(null);
  useFold(column, page, open);
  const still = useStillness("column");
  const tip = useTip();
  const places = placesOf(world.persona).filter(
    (place) => place !== "profile" && place !== "connection",
  );
  const place = view.at === "place" ? view.place : null;
  // Who needs their person stands first, among their own and among the shared ones.
  const { sorted } = useOrder(world.bots);
  const own = sorted.filter((bot) => bot.sharedBy === null);
  const shared = sorted.filter((bot) => bot.sharedBy !== null);
  const online = world.bots.filter(isOnline).length;
  const needy = world.bots.filter((bot) => openProblem(bot, world) !== null).length;
  const { is } = useData();
  return (
    // The room it takes in the end, at once; the column itself goes there over the page.
    <div
      style={{ "--open": open ? 1 : 0 } as CSSProperties}
      className="relative z-10 w-[calc(var(--column-inset)+var(--spacing)*(14+38*var(--open)))] shrink-0 control-size"
    >
      <aside
        ref={column}
        data-name="column"
        {...still}
        className="group/column absolute inset-y-0 left-0 flex w-[calc(var(--spacing)*(14+38*var(--fold)))] flex-col gap-2 surface-column p-1 pt-2"
      >
        <div className="relative h-[calc(var(--spacing)*(16-7*var(--fold)))] shrink-0">
          <span className="absolute top-0 left-0 flex h-9 w-full items-center gap-2 overflow-hidden pl-3">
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
            className="absolute top-[calc(var(--spacing)*(9-8*var(--fold)))] right-[calc(var(--spacing)*(2.5-1.5*var(--fold)))] rounded-md p-1.5 text-muted-foreground motion-fade hover:bg-accent"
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
          {is === "loading" ? (
            <ul aria-hidden className="flex flex-col gap-1">
              <ColumnLoads />
            </ul>
          ) : null}
          {is !== "here" || world.bots.length === 0 ? null : (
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
                {needy > 0 ? <NeedsYou className={CORNER} /> : null}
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
            {(is === "here" ? [...own, ...shared] : []).map((bot, at) => (
              <li key={bot.name} data-key={bot.name}>
                {at === own.length && own.length > 0 ? (
                  // A line under the heads, a heading beside the names, in the same room.
                  <span className="relative flex h-5 items-center px-1.5">
                    <span
                      aria-hidden="true"
                      className={cx(CORNER, "absolute inset-x-2 border-t")}
                    />
                    <span className={cx(NAME, "text-mark text-muted-foreground")}>
                      {shared.some((one) => one.byRole) ? "Other people's" : "Shared with you"}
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
            hidden={is !== "here"}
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
        {/* It takes room from under the list, so no row moves. */}
        <OrderOffer spot="column" open={open} className="shrink-0 px-3.5 py-2 text-note" />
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
                // Beside the name, or on the icon's corner.
                className="absolute top-[calc(50%*var(--fold))] right-[calc(var(--spacing)*(0.5+1.5*var(--fold)))] -translate-y-[calc(50%*var(--fold))]"
              >
                {is === "here" ? <PlaceCount place={one} /> : null}
              </span>
            </button>
          ))}
          <UpdateRow row={ROW} name={NAME} isOpen={open} />
          <User place={place} />
        </nav>
      </aside>
    </div>
  );
}

/** That a bot needs its person, at its row's end beside the names; folded, it's on the head's corner. */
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
  const lost = isLost(world);
  const { word, tone } = stateOf(bot, lost);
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
        <StateDot state={bot.state} isLast={lost} />
        {needsYou ? <NeedsYou className={CORNER} /> : null}
      </span>
      <span className={cx(NAME, "flex flex-col gap-0.5")}>
        <span className="truncate font-mono text-note font-semibold">{bot.name}</span>
        <span className="flex items-center gap-1.5 truncate text-xs text-muted-foreground">
          <StatusLine tone={tone} bare>
            {word}
          </StatusLine>
          {isUnfinished(bot) ? null : <span className="truncate">{doing.name}</span>}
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
