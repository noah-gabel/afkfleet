// "Servers" (D1-6): on top the presets, each with this person's own switch, and under them where bots play.
// A Member sees the servers of their own bots and no value of any; an admin sees the fleet's, what came
// with an update, and which server isn't as its preset says.
import { ChevronRightIcon, PlusIcon } from "lucide-react";
import { NOT_HERE, useAppWindow } from "../frame/window";
import { plural } from "../shared/format";
import { ServerMark } from "../shared/icons";
import { Moves } from "../shared/motion/Moves";
import { useShell } from "../shared/shell";
import { Badge, Button, Panel, Rows, ScreenHead } from "../shared/ui";
import { SERVERS } from "../shared/world/jobs";
import { hasDetails } from "../shared/world/presets";
import type { Server } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Notices } from "./Notices";
import { Outdated } from "./Outdated";
import { detailsScreen, presetScreen } from "./screens";
import { usePresetToggle } from "./usePresetToggle";
import { VersionCheck } from "./VersionCheck";
import { ANYWHERE, botsOn, broughtBy, presetsOf, stoppedOn, together, versionWords } from "./words";

export function ServersList() {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const admin = world.persona === "admin";
  const { servers } = presetsOf(world);
  const presets = SERVERS.filter(({ id }) => hasDetails(servers[id]));
  // A Member's list is where their own bots play; a fleet's other servers are an admin's matter.
  const shown = SERVERS.filter(({ id }) => admin || botsOn(world, id).length > 0);
  const unfit = SERVERS.filter(({ id }) => stoppedOn(world, id).length > 0);
  return (
    <div data-name="servers">
      <Moves className="flex flex-col gap-3">
        <ScreenHead title="Servers">
          {admin ? (
            <Button
              variant="outline"
              onClick={() => note(`Adding a server: ${NOT_HERE.toLowerCase()}`)}
            >
              <PlusIcon aria-hidden />
              Add a server
            </Button>
          ) : null}
        </ScreenHead>
        {admin ? unfit.map(({ id }) => <Outdated key={id} server={id} />) : null}
        {admin ? <Notices /> : null}
        <Panel name="presets" title="Presets">
          <p className="mb-2 text-muted-foreground">
            What a server lets your bots do beside standing there. Everyone switches them on for
            themselves.
          </p>
          <Moves as="ul" className="-mb-1 rule-y">
            {presets.map((server) => (
              <PresetRow key={server.id} server={server} />
            ))}
          </Moves>
        </Panel>
        <h2 data-key="where" className="mt-1 type-section">
          {admin ? "The fleet's servers" : "Where your bots play"}
        </h2>
        {shown.length === 0 ? (
          <p className="text-muted-foreground">Nowhere yet: you have no bot.</p>
        ) : (
          <Rows>
            {shown.map((server) => (
              <ServerRow key={server.id} server={server} admin={admin} />
            ))}
          </Rows>
        )}
      </Moves>
    </div>
  );
}

function PresetRow({ server: { id, name } }: { server: Server }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const { control, question } = usePresetToggle(id);
  const copy = presetsOf(world).servers[id];
  const bots = botsOn(world, id).length;
  const brings = together(broughtBy(copy.details));
  return (
    <li data-name="preset-row" data-key={id} className="flex flex-col gap-2.5 py-3">
      <div className="flex items-start gap-3">
        <ServerMark id={id} size="size-11" />
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <button
            type="button"
            data-name="open-preset"
            onClick={() => openServer?.(presetScreen(id))}
            className="flex items-center gap-1 self-start rounded-sm text-left font-semibold underline-offset-4 hover:underline"
          >
            {name} preset
            <ChevronRightIcon aria-hidden className="size-4 text-muted-foreground" />
          </button>
          <span>
            {brings.charAt(0).toUpperCase()}
            {brings.slice(1)}.
          </span>
          <span className="flex flex-wrap gap-x-3 text-note text-muted-foreground">
            <span>
              {bots === 0
                ? "None of your bots plays there"
                : `${plural(bots, "of your bots plays", "of your bots play")} there`}
            </span>
            <VersionCheck server={id} />
            {copy.preset === null ? <span>{versionWords(copy)}</span> : null}
          </span>
        </div>
        {control}
      </div>
      {question}
    </li>
  );
}

function ServerRow({
  server: { id, name, motd, address },
  admin,
}: {
  server: Server;
  admin: boolean;
}) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const copy = presetsOf(world).servers[id];
  const bots = botsOn(world, id);
  const has = hasDetails(copy);
  return (
    <li
      data-name="server-row"
      data-key={id}
      className="flex flex-wrap items-center gap-x-3 gap-y-2 p-3"
    >
      <ServerMark id={id} size="size-11" />
      <div className="flex min-w-0 flex-1 basis-52 flex-col gap-0.5">
        <div className="flex flex-wrap items-center gap-2">
          <span className="font-semibold">{name}</span>
          <Badge strong={has}>{has ? `${name} preset` : "No preset"}</Badge>
          {admin && has ? (
            <span data-name="preset-version" className="text-note text-muted-foreground">
              {versionWords(copy)}
            </span>
          ) : null}
        </div>
        <span className="truncate">{motd}</span>
        <span className="text-note text-muted-foreground">
          {address ?? "Its address comes with the preset"} ·{" "}
          {bots.length === 0 ? "no bot of yours" : together(bots.map((bot) => bot.name))}
        </span>
        {has || admin ? null : (
          <span className="text-note text-muted-foreground">
            {together(ANYWHERE)} work there. Selling and payouts need a preset.
          </span>
        )}
      </div>
      <div className="flex shrink-0 flex-col gap-0.5">
        <span data-name="ping" className="font-mono text-xs">
          {world.life.pings[id]} ms
        </span>
        <VersionCheck server={id} />
      </div>
      {admin ? (
        <Button
          data-name="open-details"
          variant="outline"
          size="sm"
          aria-label={`Details of ${name}`}
          onClick={() => openServer?.(detailsScreen(id))}
        >
          Details
        </Button>
      ) : null}
    </li>
  );
}
