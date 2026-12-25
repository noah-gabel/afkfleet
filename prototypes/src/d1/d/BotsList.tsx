// Option D, "Bots list": the mix both reviews of A, B and C pointed to. A's home stays, and the
// sidebar lists the person's own bots by name under "Bots", each with its state and a mark when it
// needs its person. So another bot is one click away from anywhere, as on B's rail, and a name is
// always written out. The sidebar keeps its words at every window width: a bot's page stacks into
// one column under 53rem anyway, so the words cost it nothing there.
import { BotIcon, ChevronsUpDownIcon, TriangleAlertIcon } from "lucide-react";
import { useMemo, useState } from "react";
import { Logo, Wordmark } from "../../shared/Brand";
import { BotPage } from "../../shared/bot/BotPage";
import { openProblem } from "../../shared/bot/Problem";
import { STATE } from "../../shared/bot/state";
import { Menu } from "../../shared/Menu";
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
import { BackButton, cx } from "../../shared/ui";
import type { Bot, BotState } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { Overview } from "./Overview";

type View =
  | { at: "home" }
  | { at: "bot"; name: string; from: Place | null }
  | { at: "place"; place: Place; part: AdminPart };

const HOME: View = { at: "home" };

export function BotsList() {
  const { world } = useWorld();
  const [view, setView] = useState<View>(HOME);
  const [linking, setLinking] = useState(false);
  const shell = useMemo<Shell>(
    () => ({
      // A bot opened from a place (an account, the audit log) keeps the way back to it.
      openBot: (name) =>
        setView((now) => ({ at: "bot", name, from: now.at === "place" ? now.place : null })),
      openPlace: (place, part = "people") => setView({ at: "place", place, part }),
      openLink: () => setLinking(true),
    }),
    [],
  );
  const bot = view.at === "bot" ? world.bots.find((one) => one.name === view.name) : undefined;
  return (
    <ShellContext value={shell}>
      <div className="flex h-full">
        <Sidebar view={view} onHome={() => setView(HOME)} />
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
        <LinkAccount onClose={() => setLinking(false)} onLinked={() => setView(HOME)} />
      ) : null}
    </ShellContext>
  );
}

const ENTRY =
  "relative flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left hover:bg-accent aria-[current=page]:bg-here aria-[current=page]:font-semibold aria-[current=page]:text-chosen";

/** How many bots the sidebar names before it sends the rest to the home screen. */
const NAMED = 8;

function Sidebar({ view, onHome }: { view: View; onHome: () => void }) {
  const { world } = useWorld();
  const { openBot } = useShell();
  const places = placesOf(world.persona).filter(
    (place) => place !== "profile" && place !== "connection",
  );
  const place = view.at === "place" ? view.place : view.at === "bot" ? view.from : null;
  const own = world.bots.filter((bot) => bot.sharedBy === null);
  const shared = world.bots.filter((bot) => bot.sharedBy !== null);
  const named = [...own, ...shared].slice(0, NAMED);
  const more = world.bots.length - named.length;
  return (
    <aside
      data-name="bots-list"
      className="flex w-52 shrink-0 flex-col gap-3 border-r bg-sidebar p-3 text-sidebar-foreground @max-[66rem]/app:w-44 @max-[66rem]/app:p-2"
    >
      <div className="flex h-8 shrink-0 items-center gap-2 px-3">
        <Logo />
        <span className="text-base tracking-tight">
          <Wordmark />
        </span>
      </div>
      <nav
        aria-label="Main"
        className="-m-1 flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto p-1"
      >
        <button
          type="button"
          data-name="nav-bots"
          aria-current={view.at === "home" ? "page" : undefined}
          onClick={onHome}
          className={ENTRY}
        >
          <BotIcon aria-hidden className="size-4.5 shrink-0" />
          <span className="flex-1">Bots</span>
        </button>
        {named.length === 0 ? null : (
          <ul aria-label="Your bots" className="mb-1 ml-5 flex flex-col border-l pl-1.5">
            {named.map((bot, at) => (
              <li key={bot.name}>
                {at === own.length && own.length > 0 ? (
                  <p className="px-2 pt-1.5 pb-0.5 text-mark text-muted-foreground">
                    Shared with you
                  </p>
                ) : null}
                <BotEntry
                  bot={bot}
                  current={view.at === "bot" && view.name === bot.name}
                  onOpen={() => openBot(bot.name)}
                />
              </li>
            ))}
            {more > 0 ? (
              <li>
                <button
                  type="button"
                  onClick={onHome}
                  className="w-full rounded-md px-2 py-1 text-left text-note text-muted-foreground hover:bg-accent"
                >
                  and {more} more
                </button>
              </li>
            ) : null}
          </ul>
        )}
        {places.map((one) => (
          <PlaceEntry key={one} place={one} current={place === one} />
        ))}
      </nav>
      <User place={view.at === "place" ? view.place : null} />
    </aside>
  );
}

/** A state as a small shape, as the tiles' dots are: full, hollow, or a diamond. */
const MARK: Record<BotState, string> = {
  online: "rounded-full bg-success",
  reconnecting: "rounded-full border-2 border-warning",
  starting: "rounded-full border-2 border-info",
  stopping: "rounded-full border-2 border-info",
  stopped: "rounded-full border-2 border-muted-foreground",
  waiting: "rotate-45 rounded-sm bg-warning",
  approval: "rotate-45 rounded-sm border-2 border-info",
  refused: "rounded-sm border-2 border-warning",
  unset: "rounded-sm border-2 border-muted-foreground",
  taken: "rounded-sm bg-info",
};

function BotEntry({ bot, current, onOpen }: { bot: Bot; current: boolean; onOpen: () => void }) {
  const { world } = useWorld();
  const needsYou = openProblem(bot, world) !== null;
  return (
    <button
      type="button"
      aria-current={current ? "page" : undefined}
      data-name="bot-row"
      aria-label={`${bot.name}, ${STATE[bot.state].word}${needsYou ? ", needs you" : ""}`}
      onClick={onOpen}
      className="flex w-full items-center gap-2 rounded-md px-2 py-1 text-left hover:bg-accent aria-[current=page]:bg-here aria-[current=page]:font-semibold aria-[current=page]:text-chosen"
    >
      <span aria-hidden="true" className={cx("size-2.5 shrink-0", MARK[bot.state])} />
      <span className="min-w-0 flex-1 truncate font-mono text-note">{bot.name}</span>
      {needsYou ? (
        <TriangleAlertIcon aria-hidden className="size-3.5 shrink-0 text-warning" />
      ) : null}
    </button>
  );
}

function PlaceEntry({ place, current }: { place: Place; current: boolean }) {
  const { openPlace } = useShell();
  return (
    <button
      type="button"
      data-name={`nav-${place}`}
      aria-current={current ? "page" : undefined}
      onClick={() => openPlace(place)}
      className={ENTRY}
    >
      <PlaceIcon place={place} />
      <span className="flex-1">{PLACE_NAMES[place]}</span>
      <PlaceCount place={place} />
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
      triggerClassName="flex w-full items-center gap-2 rounded-lg border control-plain px-3 py-2 text-left motion-fade"
      trigger={
        <>
          <span className="min-w-0 flex-1 truncate font-semibold">{world.me}</span>
          <ChevronsUpDownIcon aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
        </>
      }
    />
  );
}
