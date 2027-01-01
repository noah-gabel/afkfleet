// "Servers" (D1-6, D9-1 to D9-4): on top the presets that come with afkfleet, which apply by themselves, then
// the person's own and those shared with the fleet, then where their bots play. Nothing here is switched. A row
// says what it is and what waits there; everything else is a click away, on its screen or in its window.
import { ChevronRightIcon, PlusIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { plural } from "../shared/format";
import { Help } from "../shared/Help";
import { ServerMark } from "../shared/icons";
import { Moves } from "../shared/motion/Moves";
import { Block } from "../shared/screens/Block";
import { useShell } from "../shared/shell";
import { Badge, Button, Rows, ScreenHead } from "../shared/ui";
import {
  botsVersion,
  SERVERS,
  serverNameOf,
  serverOf,
  serverOfPreset,
  versionOf,
} from "../shared/world/jobs";
import { detailOf, type OwnPreset } from "../shared/world/presets";
import { changedInOriginal, heldOn } from "../shared/world/servers";
import { repliesAt } from "../shared/world/suggest";
import type { Bot, Server } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { useNow } from "../today/now";
import { AddressSheet } from "../today/ServerAddress";
import { ServerSheet } from "../today/ServerSheet";
import { entriesOf } from "../today/servers";
import { newScreen, ownScreen, shippedScreen } from "./screens";
import { asksWords, goByOwn, goByShipped, presetsOf } from "./words";

export function ServersList() {
  const { world } = useWorld();
  const { openServer } = useShell();
  const now = useNow();
  const [open, setOpen] = useState<string | null>(null);
  const [adds, setAdds] = useState(false);
  const admin = world.persona === "admin";
  const { shipped, own } = presetsOf(world);
  const come = SERVERS.filter(({ id }) => shipped[id] !== undefined);
  // The person's own first. One of somebody else's that isn't shared isn't here.
  const made = own
    .filter((one) => one.owner === world.me || one.shared)
    .toSorted((one, other) => Number(other.owner === world.me) - Number(one.owner === world.me));
  const played = placesOf(world.bots);
  const entries = entriesOf(now);
  const places = admin
    ? [
        ...played,
        ...entries
          .filter(({ name }) => !played.some(({ server }) => server.name === name))
          .map(({ name, address }) => ({
            server: { ...serverOf("other"), name, address },
            bots: [],
          })),
      ]
    : played;
  const place = places.find(({ server }) => server.name === open);
  return (
    <div data-name="servers">
      <Moves className="flex flex-col gap-cards">
        <ScreenHead title="Servers" />
        <Block
          key="places"
          name="places"
          title={admin ? "Servers of this fleet" : "Where your bots play"}
          aside={
            admin ? (
              <Button
                data-name="add-server"
                variant="outline"
                size="sm"
                onClick={() => setAdds(true)}
              >
                <PlusIcon aria-hidden />
                Add a server
              </Button>
            ) : null
          }
        >
          {places.length === 0 ? (
            <p className="text-muted-foreground">Nowhere yet: you have no bot.</p>
          ) : (
            <Rows>
              {places.map(({ server, bots }) => (
                <Row
                  key={server.name}
                  name="server-row"
                  mark={server.id}
                  label={server.name}
                  news={
                    bots.length > 0 && versionOf(server, world) !== botsVersion(world)
                      ? `Runs Minecraft ${versionOf(server, world)}, your bots ${botsVersion(world)}`
                      : null
                  }
                  about={bots.length === 0 ? "No bot" : plural(bots.length, "bot")}
                  onOpen={() => setOpen(server.name)}
                />
              ))}
            </Rows>
          )}
        </Block>
        <Block
          key="shipped"
          name="shipped-presets"
          title="Presets that come with afkfleet"
          aside={
            <Help about="Presets">
              <p>
                A preset knows a server: what to type there, and what the answers mean. Selling,
                payouts and the auction need one.
              </p>
              <p>
                One that comes with afkfleet applies by itself to every bot on its server. One of
                the fleet's is used once someone with Manage picks it on the bot's page.
              </p>
            </Help>
          }
        >
          <Rows>
            {come.map((server) => (
              <ShippedRow key={server.id} server={server} />
            ))}
          </Rows>
        </Block>
        <Block
          key="own"
          name="own-presets"
          title="Made in this fleet"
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
          {made.length === 0 ? (
            <p data-name="no-own-presets" className="text-muted-foreground">
              None yet. Anyone can make one, for any server.
            </p>
          ) : (
            <Rows>
              {made.map((preset) => (
                <OwnRow key={preset.id} preset={preset} />
              ))}
            </Rows>
          )}
        </Block>
      </Moves>
      {place === undefined ? null : (
        <ServerSheet
          server={place.server}
          bots={place.bots}
          isEntry={entries.some(({ name }) => name === open)}
          onClose={() => setOpen(null)}
        />
      )}
      {adds ? <AddressSheet onClose={() => setAdds(false)} /> : null}
    </div>
  );
}

/** A row that opens what it names: under the name only what waits for the person there. */
function Row({
  name,
  mark,
  label,
  badge = null,
  about,
  news,
  onOpen,
}: {
  name: string;
  mark: Server["id"];
  label: string;
  badge?: ReactNode;
  about: string;
  news: string | null;
  onOpen: () => void;
}) {
  return (
    <li data-name={name} data-key={label}>
      <button
        type="button"
        data-name={`open-${name}`}
        aria-label={`Open ${label}`}
        onClick={onOpen}
        className="flex min-h-14 w-full items-center gap-3 px-3 py-2 text-left -outline-offset-2 hover:bg-accent"
      >
        <ServerMark id={mark} />
        <span className="flex min-w-0 flex-1 flex-col gap-0.5">
          <span className="flex flex-wrap items-center gap-x-2 gap-y-0.5">
            <span className="font-semibold">{label}</span>
            {badge}
          </span>
          {news === null ? null : (
            <span
              data-name="preset-news"
              className="text-note font-semibold tone-warning tone-word"
            >
              {news}
            </span>
          )}
        </span>
        <span className="shrink-0 text-note text-muted-foreground">{about}</span>
        <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      </button>
    </li>
  );
}

const suggestedWords = (many: number): string =>
  many === 1 ? "An answer to a payout is suggested" : `${many} answers to a payout are suggested`;

const usedBy = (bots: readonly Bot[]): string =>
  bots.length === 0 ? "Not used" : `Used by ${plural(bots.length, "bot")}`;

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
    <Row
      name="shipped-row"
      mark={server.id}
      label={server.name}
      about={usedBy(bots)}
      news={
        first !== undefined
          ? detailOf(first.key).kind === "command"
            ? "A command doesn't work any more"
            : "Something isn't as it says any more"
          : admin && shipped.asks.length > 0
            ? `The new version has its own value for ${asksWords(shipped)}`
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
  const replies = repliesAt(world, { own: preset.id }).length;
  return (
    <Row
      name="own-row"
      mark={server.id}
      label={preset.name}
      badge={
        <Badge strong={isMine}>
          {isMine ? (preset.shared ? "Yours, shared" : "Only you") : `By ${preset.owner}`}
        </Badge>
      }
      about={usedBy(goByOwn(world, preset.id))}
      news={
        replies > 0
          ? suggestedWords(replies)
          : isMine && changedInOriginal(world, preset) !== null
            ? `The ${server.name} preset has changed, your copy hasn't`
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
