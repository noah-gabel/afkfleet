// The Minecraft servers bots can play on. Everyone reads the list, since everyone picks one for a
// bot; only an admin adds and edits.
import { PlusIcon } from "lucide-react";
import { usePresetSwitch } from "../../frame/preset";
import { NOT_HERE, useAppWindow } from "../../frame/window";
import { useActivity } from "../activity";
import { plural } from "../format";
import { ServerMark } from "../icons";
import { Badge, Button, Panel, Rows, ScreenHead, Switch } from "../ui";
import { botsVersion, SERVERS, versionOf } from "../world/jobs";
import { useWorld } from "../world/world";

export function Servers() {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const admin = world.persona === "admin";
  const inD1 = useActivity() === null;
  return (
    <div data-name="servers" className="flex flex-col gap-3">
      <ScreenHead title="Servers">
        {admin ? (
          <Button onClick={() => note(`Adding a server: ${NOT_HERE.toLowerCase()}`)}>
            <PlusIcon aria-hidden />
            Add a server
          </Button>
        ) : null}
      </ScreenHead>
      {inD1 ? null : <Presets />}
      <p className="text-muted-foreground">
        Where your bots can play.{admin ? null : " An admin keeps this list."}
      </p>
      <Rows>
        {SERVERS.map((server) => {
          const version = versionOf(server, world);
          const matches = version === botsVersion(world);
          const bots = world.bots.filter((bot) => bot.server === server.id).length;
          return (
            <li
              data-name="server-row"
              key={server.id}
              className="flex flex-wrap items-center gap-x-3 gap-y-2 p-3"
            >
              <ServerMark id={server.id} size="size-11" />
              <div className="flex min-w-0 flex-1 basis-52 flex-col gap-0.5">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-semibold">{server.name}</span>
                  <Badge strong={server.preset}>
                    {server.preset ? `${server.name} preset` : "No preset"}
                  </Badge>
                </div>
                <span className="truncate">{server.motd}</span>
                <span className="text-note text-muted-foreground">
                  {server.address === null ? "Address from the preset" : server.address}
                  {" · "}
                  {bots === 0 ? "none of your bots" : plural(bots, "of your bots", "of your bots")}
                </span>
              </div>
              <div className="flex w-36 shrink-0 flex-col gap-0.5">
                <span data-name="ping" className="font-mono text-xs">
                  {world.life.pings[server.id]} ms
                </span>
                <span
                  className={`text-note ${matches ? "text-muted-foreground" : "tone-warning tone-word"}`}
                >
                  {matches
                    ? `${version}, matches`
                    : `Runs ${version}, your bots run ${botsVersion(world)}`}
                </span>
              </div>
              {admin ? (
                <Button
                  variant="outline"
                  size="sm"
                  aria-label={`Edit ${server.name}`}
                  onClick={() => note(`Editing a server: ${NOT_HERE.toLowerCase()}`)}
                >
                  Edit
                </Button>
              ) : null}
            </li>
          );
        })}
      </Rows>
    </div>
  );
}

/** The presets that ship with the app, each with this person's own switch (D1-3, D1-6). */
function Presets() {
  const { on, setOn } = usePresetSwitch();
  return (
    <Panel name="presets" title="Presets">
      <div className="flex items-start gap-3">
        <ServerMark id="hugo" size="size-11" />
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <span className="font-semibold">HugoSMP preset</span>
          <span>Selling, payouts, the auction, balance and stars, for your bots on HugoSMP.</span>
          <span className="text-note text-muted-foreground">
            {on
              ? "On for you. Everyone switches it on for themselves."
              : "Off for you. What your bots already do goes on."}
          </span>
        </div>
        <Switch label="HugoSMP preset" on={on} onChange={setOn} />
      </div>
    </Panel>
  );
}
