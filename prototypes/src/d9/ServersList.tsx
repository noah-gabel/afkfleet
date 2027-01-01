// "Servers" (D1-6, D9-1 to D9-4): on top the presets that come with afkfleet, which apply by themselves, then
// the person's own and those shared with the fleet, then where their bots play. Nothing here is switched.
import { ChevronRightIcon, PlusIcon } from "lucide-react";
import type { ReactNode } from "react";
import { capital, plural } from "../shared/format";
import { ServerMark } from "../shared/icons";
import { Moves } from "../shared/motion/Moves";
import { useShell } from "../shared/shell";
import { Badge, Button, Panel, Rows, ScreenHead } from "../shared/ui";
import { SERVERS, serverNameOf, serverOf, serverOfPreset } from "../shared/world/jobs";
import { detailOf, type OwnPreset } from "../shared/world/presets";
import { changedInOriginal, heldOn } from "../shared/world/servers";
import { repliesAt } from "../shared/world/suggest";
import type { Bot, Server } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { linesScreen, newScreen, ownScreen, shippedScreen } from "./screens";
import { VersionCheck } from "./VersionCheck";
import {
  asksWords,
  broughtBy,
  goByOwn,
  goByShipped,
  presetsOf,
  together,
  versionWords,
} from "./words";

export function ServersList() {
  const { world } = useWorld();
  const { openServer } = useShell();
  const admin = world.persona === "admin";
  const { shipped, own } = presetsOf(world);
  const come = SERVERS.filter(({ id }) => shipped[id] !== undefined);
  // The person's own first. One of somebody else's that isn't shared isn't here.
  const made = own
    .filter((one) => one.owner === world.me || one.shared)
    .toSorted((one, other) => Number(other.owner === world.me) - Number(one.owner === world.me));
  const played = placesOf(world.bots);
  return (
    <div data-name="servers">
      <Moves className="flex flex-col gap-3">
        <ScreenHead title="Servers" />
        <Panel name="shipped-presets" title="Presets that come with afkfleet">
          <p className="mb-2 text-muted-foreground">
            A preset knows a server: what to type there, and what the answers mean. It applies by
            itself to every bot on its server.
          </p>
          <Moves as="ul" className="-mb-1 rule-y">
            {come.map((server) => (
              <ShippedRow key={server.id} server={server} />
            ))}
          </Moves>
        </Panel>
        <Panel
          name="own-presets"
          title="Your own, and shared with the fleet"
          aside={
            <Button
              data-name="new-preset"
              variant="outline"
              size="sm"
              onClick={() => openServer(newScreen())}
            >
              <PlusIcon aria-hidden />
              New preset
            </Button>
          }
        >
          <p className="mb-2 text-muted-foreground">
            Anyone can make one, for any server. A bot goes by it once someone with Manage picks it
            on the bot's page.
          </p>
          {made.length === 0 ? (
            <p data-name="no-own-presets">None yet.</p>
          ) : (
            <Moves as="ul" className="-mb-1 rule-y">
              {made.map((preset) => (
                <OwnRow key={preset.id} preset={preset} />
              ))}
            </Moves>
          )}
        </Panel>
        <h2 data-key="where" className="mt-1 type-section">
          Where your bots play
        </h2>
        {played.length === 0 ? (
          <p className="text-muted-foreground">Nowhere yet: you have no bot.</p>
        ) : (
          <Rows>
            {played.map(({ server, bots }) => (
              <ServerRow key={server.name} server={server} bots={bots} admin={admin} />
            ))}
          </Rows>
        )}
      </Moves>
    </div>
  );
}

/** A preset's row: its name leads to its screen, `about` and `more` stand under it. */
function PresetRow({
  name,
  label,
  server,
  badge,
  about,
  more,
  news,
  onOpen,
}: {
  name: string;
  label: string;
  server: Server;
  badge?: ReactNode;
  about: string;
  more: ReactNode;
  /** What waits for the person there. */
  news: string | null;
  onOpen: () => void;
}) {
  return (
    <li data-name={name} className="flex items-start gap-3 py-3">
      <ServerMark id={server.id} size="size-11" />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="flex flex-wrap items-center gap-x-2 gap-y-0.5">
          <button
            type="button"
            data-name="open-preset"
            onClick={onOpen}
            className="flex items-center gap-1 rounded-sm text-left font-semibold underline-offset-4 hover:underline"
          >
            {label}
            <ChevronRightIcon aria-hidden className="size-4 text-muted-foreground" />
          </button>
          {badge}
        </span>
        <span>{about}</span>
        <span className="flex flex-wrap gap-x-3 text-note text-muted-foreground">{more}</span>
        {news === null ? null : (
          <span data-name="preset-news" className="text-note font-semibold tone-warning tone-word">
            {news}
          </span>
        )}
      </div>
    </li>
  );
}

const suggestedWords = (many: number): string =>
  many === 1
    ? "An answer to a payout is suggested. You can add it."
    : `${many} answers to a payout are suggested. You can add them.`;

const usedBy = (bots: readonly Bot[]): string =>
  bots.length === 0
    ? "None of your bots uses it"
    : plural(bots.length, "of your bots uses it", "of your bots use it");

function ShippedRow({ server }: { server: Server }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const shipped = presetsOf(world).shipped[server.id];
  if (shipped === undefined) {
    return null;
  }
  const admin = world.persona === "admin";
  const bots = goByShipped(world, server.id);
  const held = admin ? heldOn(world, (bot) => bots.includes(bot)) : [];
  // A command that's suggested already waits for the bots' own people, and not for an admin.
  const [first] = held.filter(({ key }) => shipped.suggested[key] === undefined);
  const replies = repliesAt(world, { server: server.id }).length;
  return (
    <PresetRow
      name="shipped-row"
      label={server.name}
      server={server}
      about={`Brings ${together(broughtBy(shipped.details))}.`}
      more={
        <>
          <span>{usedBy(bots)}</span>
          <VersionCheck server={server.id} />
          <span>{versionWords(shipped)}</span>
        </>
      }
      news={
        first !== undefined
          ? detailOf(first.key).kind === "command"
            ? "A command doesn't work any more. You can suggest another one."
            : "Something isn't as it says any more. You can put it right."
          : admin && shipped.asks.length > 0
            ? `The new version has its own value for ${asksWords(shipped)}. You decide.`
            : replies > 0
              ? suggestedWords(replies)
              : null
      }
      onOpen={() =>
        openServer(
          shippedScreen(
            server.id,
            first?.key ?? (shipped.asks.length === 0 && replies > 0 ? "paid" : undefined),
          ),
        )
      }
    />
  );
}

function OwnRow({ preset }: { preset: OwnPreset }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const server = serverOfPreset(preset);
  const isMine = preset.owner === world.me;
  const brings = broughtBy(preset.details);
  const replies = repliesAt(world, { own: preset.id }).length;
  return (
    <PresetRow
      name="own-row"
      label={preset.name}
      server={server}
      badge={
        <Badge strong={isMine}>
          {isMine ? (preset.shared ? "Yours, shared" : "Only you") : `By ${preset.owner}`}
        </Badge>
      }
      about={
        brings.length === 0
          ? `For ${server.name}. Nothing is filled in yet.`
          : `For ${server.name}: ${together(brings)}.`
      }
      more={
        <>
          <span>{usedBy(goByOwn(world, preset.id))}</span>
          <VersionCheck server={preset.server} />
        </>
      }
      news={
        replies > 0
          ? suggestedWords(replies)
          : isMine && changedInOriginal(world, preset) !== null
            ? `The ${server.name} preset has changed. Your copy hasn't.`
            : null
      }
      onOpen={() => openServer(ownScreen(preset.id, replies > 0 ? "paid" : undefined))}
    />
  );
}

/** Where `bots` play, each place with its bots: one that only its address tells stands under its name. */
function placesOf(bots: readonly Bot[]): { server: Server; bots: readonly Bot[] }[] {
  const names = [...new Set(bots.map(serverNameOf))];
  return names.flatMap((name) => {
    const there = bots.filter((bot) => serverNameOf(bot) === name);
    const [first] = there;
    return first === undefined
      ? []
      : [
          {
            server: {
              ...serverOf(first.server),
              name,
              address: first.address ?? serverOf(first.server).address,
            },
            bots: there,
          },
        ];
  });
}

function ServerRow({
  server,
  bots,
  admin,
}: {
  server: Server;
  bots: readonly Bot[];
  admin: boolean;
}) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const { id, name, motd, address } = server;
  return (
    <li
      data-name="server-row"
      data-key={name}
      className="flex flex-wrap items-center gap-x-3 gap-y-2 p-3"
    >
      <ServerMark id={id} size="size-11" />
      <div className="flex min-w-0 flex-1 basis-52 flex-col gap-0.5">
        <span className="font-semibold">{name}</span>
        {motd === "" ? null : <span className="truncate">{motd}</span>}
        <span className="text-note text-muted-foreground">
          {address === null ? "" : `${address} · `}
          {capital(together(bots.map((bot) => bot.name)))}
        </span>
      </div>
      <div className="flex w-44 shrink-0 flex-col gap-0.5">
        <span data-name="ping" className="font-mono text-xs">
          {world.life.pings[id]} ms
        </span>
        <VersionCheck server={id} />
      </div>
      {admin ? (
        <Button
          variant="outline"
          size="sm"
          data-name="players-lines"
          aria-label={`How a player's line looks on ${name}`}
          onClick={() => openServer(linesScreen(id))}
        >
          Players' lines
        </Button>
      ) : null}
    </li>
  );
}
