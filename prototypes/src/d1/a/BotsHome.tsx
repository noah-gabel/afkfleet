// Option A, "Bots home": a short sidebar, the list of bots as the home screen, and a bot's page
// behind each card, with a way back. The sidebar shows only icons in a narrow window, by the window's
// own width.
import { BotIcon, ChevronsUpDownIcon } from "lucide-react";
import { useMemo, useState } from "react";
import { useTip } from "../../frame/window";
import { Logo, Wordmark } from "../../shared/Brand";
import { BotPage } from "../../shared/bot/BotPage";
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
} from "../../shared/shell";
import { BackButton } from "../../shared/ui";
import { useWorld } from "../../shared/world/world";
import { Home } from "./Home";

type View =
  | { at: "home" }
  | { at: "bot"; name: string; from: Exclude<View, { at: "bot" }> }
  | { at: "place"; place: Place; part: AdminPart };

const HOME: View = { at: "home" };

export function BotsHome() {
  const { world } = useWorld();
  const [view, setView] = useState<View>(HOME);
  const [linking, setLinking] = useState(false);
  const shell = useMemo<Shell>(
    () => ({
      openBot: (name) =>
        setView((now) => ({ at: "bot", name, from: now.at === "bot" ? now.from : now })),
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
              <BackButton
                to={view.from.at === "place" ? PLACE_NAMES[view.from.place] : "Bots"}
                onClick={() => setView(view.from)}
              />
              <BotPage bot={bot} />
            </div>
          ) : (
            <Home />
          )}
        </main>
      </div>
      {linking ? (
        <LinkAccount onClose={() => setLinking(false)} onLinked={() => setView(HOME)} />
      ) : null}
    </ShellContext>
  );
}

/** Under this width of the window the sidebar shows only icons, as the app's does today. */
const ENTRY =
  "flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left hover:bg-accent aria-[current=page]:bg-accent aria-[current=page]:font-semibold aria-[current=page]:text-primary @max-[66rem]/app:justify-center @max-[66rem]/app:px-0";
const LABEL = "@max-[66rem]/app:sr-only";

function Sidebar({ view, onHome }: { view: View; onHome: () => void }) {
  const { world } = useWorld();
  const places = placesOf(world.persona).filter(
    (place) => place !== "profile" && place !== "connection",
  );
  const place = view.at === "place" ? view.place : null;
  // A bot's page belongs to where it was opened from.
  const onBots = view.at === "home" || (view.at === "bot" && view.from.at === "home");
  const under = view.at === "bot" && view.from.at === "place" ? view.from.place : place;
  return (
    <aside
      data-name="sidebar"
      className="flex w-52 shrink-0 flex-col gap-3 border-r bg-sidebar p-3 text-sidebar-foreground @max-[66rem]/app:w-16 @max-[66rem]/app:p-2"
    >
      <div className="flex h-8 shrink-0 items-center gap-2 px-3 @max-[66rem]/app:justify-center @max-[66rem]/app:px-0">
        <Logo />
        <span className={`text-base tracking-tight ${LABEL}`}>
          <Wordmark />
        </span>
      </div>
      <nav
        aria-label="Main"
        className="-m-1 flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto p-1"
      >
        <Entry name="Bots" current={onBots} onOpen={onHome}>
          <BotIcon aria-hidden className="size-4.5 shrink-0" />
        </Entry>
        {places.map((one) => (
          <PlaceEntry key={one} place={one} current={under === one} />
        ))}
      </nav>
      <User place={place} />
    </aside>
  );
}

function PlaceEntry({ place, current }: { place: Place; current: boolean }) {
  return (
    <ShellContext.Consumer>
      {({ openPlace }) => (
        <Entry
          name={PLACE_NAMES[place]}
          current={current}
          onOpen={() => openPlace(place)}
          count={<PlaceCount place={place} />}
        >
          <PlaceIcon place={place} />
        </Entry>
      )}
    </ShellContext.Consumer>
  );
}

function Entry({
  name,
  current,
  onOpen,
  count,
  children,
}: {
  name: string;
  current: boolean;
  onOpen: () => void;
  count?: React.ReactNode;
  children: React.ReactNode;
}) {
  const tip = useTip();
  return (
    <button
      type="button"
      data-name={`nav-${name.toLowerCase()}`}
      aria-current={current ? "page" : undefined}
      onClick={onOpen}
      className={`relative ${ENTRY}`}
      {...tip(name)}
    >
      {children}
      <span className={`flex-1 ${LABEL}`}>{name}</span>
      <span className="@max-[66rem]/app:absolute @max-[66rem]/app:top-0 @max-[66rem]/app:right-0.5">
        {count}
      </span>
    </button>
  );
}

/** The person's name, which opens their Profile and the Connection. */
function User({ place }: { place: Place | null }) {
  const { world } = useWorld();
  const own: readonly Place[] = ["profile", "connection"];
  return (
    <ShellContext.Consumer>
      {({ openPlace }) => (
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
          triggerClassName="flex w-full items-center gap-2 rounded-lg border bg-card px-3 py-2 text-left hover:bg-accent @max-[66rem]/app:justify-center @max-[66rem]/app:px-0"
          trigger={
            <>
              <span className="min-w-0 flex-1 truncate font-semibold @max-[66rem]/app:hidden">
                {world.me}
              </span>
              <span
                aria-hidden="true"
                className="hidden font-mono text-xs font-semibold uppercase @max-[66rem]/app:inline"
              >
                {world.me.slice(0, 2)}
              </span>
              <ChevronsUpDownIcon
                aria-hidden
                className="size-3.5 shrink-0 text-muted-foreground @max-[66rem]/app:hidden"
              />
            </>
          }
        />
      )}
    </ShellContext.Consumer>
  );
}
