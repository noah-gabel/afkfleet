// Option C, "Server board": the server where the bots play is the frame. A bar names it and holds
// three tabs: Board, Activity and Setup. There's no sidebar.
import { ChevronDownIcon } from "lucide-react";
import { useMemo, useState } from "react";
import { plural } from "../../shared/format";
import { ServerMark } from "../../shared/icons";
import { Menu } from "../../shared/Menu";
import { PlaceArea } from "../../shared/PlaceList";
import { EventTimeline, FilteredEvents } from "../../shared/screens/EventTimeline";
import { LinkAccount } from "../../shared/screens/LinkAccount";
import { type AdminPart, type Place, type Shell, ShellContext } from "../../shared/shell";
import { CountBadge, ScreenHead } from "../../shared/ui";
import { SERVERS, serverOf } from "../../shared/world/jobs";
import type { FleetEvent, ServerId, World } from "../../shared/world/types";
import { useWorld, waitingFor } from "../../shared/world/world";
import { Board } from "./Board";

type Tab = "board" | "activity" | "setup";
const TABS: readonly { tab: Tab; name: string }[] = [
  { tab: "board", name: "Board" },
  { tab: "activity", name: "Activity" },
  { tab: "setup", name: "Setup" },
];

/** The servers the person's bots play on; before the first bot, the one they named. */
function serversOf(world: World): readonly ServerId[] {
  const used = SERVERS.filter((server) => world.bots.some((bot) => bot.server === server.id));
  return used.length === 0 ? [world.playsOn] : used.map((server) => server.id);
}

export function ServerBoard() {
  const { world } = useWorld();
  const servers = serversOf(world);
  const [chosen, setServer] = useState<ServerId | null>(null);
  const server = servers.find((id) => id === chosen) ?? servers[0] ?? world.playsOn;
  const [tab, setTab] = useState<Tab>("board");
  const [open, setOpen] = useState<string | null>(null);
  const [place, setPlace] = useState<Place>("accounts");
  const [part, setPart] = useState<AdminPart>("people");
  const [linking, setLinking] = useState(false);
  const { bots } = world;
  const shell = useMemo<Shell>(
    () => ({
      openBot: (name) => {
        // The bar follows the bot: its server is what the board shows.
        setServer(bots.find((bot) => bot.name === name)?.server ?? null);
        setOpen(name);
        setTab("board");
      },
      openPlace: (next, nextPart = "people") => {
        // The audit log has one home here, the activity.
        if (next === "admin" && nextPart === "audit") {
          setTab("activity");
          return;
        }
        setPlace(next);
        setPart(nextPart);
        setTab("setup");
      },
      openLink: () => setLinking(true),
    }),
    [bots],
  );
  return (
    <ShellContext value={shell}>
      <div className="flex h-full flex-col">
        <TopBar
          server={server}
          servers={servers}
          onServer={(next) => {
            setServer(next);
            setOpen(null);
          }}
          tab={tab}
          onTab={setTab}
        />
        <div className="flex min-h-0 flex-1">
          {tab === "board" ? (
            <Board server={server} open={open} onOpen={setOpen} />
          ) : tab === "activity" ? (
            <Activity server={server} />
          ) : (
            <PlaceArea name="Setup" place={place} part={part} />
          )}
        </div>
      </div>
      {linking ? (
        <LinkAccount
          onClose={() => setLinking(false)}
          onLinked={(name) => {
            setServer(world.playsOn);
            setOpen(name);
            setTab("board");
          }}
        />
      ) : null}
    </ShellContext>
  );
}

function TopBar({
  server,
  servers,
  onServer,
  tab,
  onTab,
}: {
  server: ServerId;
  servers: readonly ServerId[];
  onServer: (server: ServerId) => void;
  tab: Tab;
  onTab: (tab: Tab) => void;
}) {
  const { world } = useWorld();
  const { name } = serverOf(server);
  const waiting = waitingFor(world);
  const title = (
    <>
      <ServerMark id={server} size="size-7" />
      <span className="truncate text-base font-semibold tracking-tight">{name}</span>
    </>
  );
  return (
    <header
      data-name="top-bar"
      className="flex h-13 shrink-0 items-center gap-4 border-b bg-sidebar px-4 text-sidebar-foreground"
    >
      {servers.length === 1 ? (
        <span className="flex min-w-0 items-center gap-2">{title}</span>
      ) : (
        <Menu
          name="server-menu"
          label={`Server: ${name}. Change it`}
          side="below"
          items={servers.map((id) => ({
            key: id,
            label: (
              <>
                <ServerMark id={id} size="size-6" />
                <span className="flex-1">{serverOf(id).name}</span>
                <span className="text-note font-normal text-muted-foreground">
                  {plural(world.bots.filter((bot) => bot.server === id).length, "bot")}
                </span>
              </>
            ),
            current: id === server,
            onChoose: () => onServer(id),
          }))}
          triggerClassName="-ml-1.5 flex min-w-0 items-center gap-2 rounded-lg px-1.5 py-1 hover:bg-accent"
          trigger={
            <>
              {title}
              <ChevronDownIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
            </>
          }
        />
      )}
      <nav aria-label="Main" className="flex h-full gap-1">
        {TABS.map((one) => (
          <button
            key={one.tab}
            type="button"
            data-name={`tab-${one.tab}`}
            aria-current={one.tab === tab ? "page" : undefined}
            onClick={() => onTab(one.tab)}
            className="-mb-px inline-flex items-center gap-1.5 border-b-2 border-transparent px-3 text-muted-foreground -outline-offset-4 hover:text-foreground aria-[current=page]:border-primary aria-[current=page]:font-semibold aria-[current=page]:text-foreground"
          >
            {one.name}
            {one.tab === "setup" ? (
              <CountBadge count={waiting.accounts + waiting.admin} what="waiting for you" />
            ) : null}
          </button>
        ))}
      </nav>
    </header>
  );
}

/** What happened on `server`, and for an admin the audit log with it: one list, one set of filters. */
function Activity({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const here = new Set(world.bots.filter((bot) => bot.server === server).map((bot) => bot.name));
  const isHere = (event: FleetEvent) => event.bot === null || here.has(event.bot);
  const events = world.events.filter(isHere);
  const { name } = serverOf(server);
  const admin = world.persona === "admin";
  return (
    <main className="min-w-0 flex-1 overflow-y-auto p-4">
      <div data-name="activity" className="mx-auto flex max-w-3xl flex-col gap-3">
        <ScreenHead title="Activity" />
        <p className="text-muted-foreground">
          {admin
            ? `What your bots did on ${name}, and the whole fleet's audit log.`
            : `What your bots did on ${name} while you were away.`}
        </p>
        {events.length === 0 ? (
          <p className="rounded-lg border border-dashed border-input px-4 py-8 text-center text-muted-foreground">
            Nothing happened yet.
          </p>
        ) : admin ? (
          <FilteredEvents isShown={isHere} />
        ) : (
          <EventTimeline events={events} />
        )}
      </div>
    </main>
  );
}
