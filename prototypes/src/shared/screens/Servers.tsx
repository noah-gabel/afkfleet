// The Minecraft servers bots can play on. Everyone reads the list, since everyone picks one for a
// bot; only an admin adds and edits.
import { PlusIcon } from "lucide-react";
import { NOT_HERE, useAppWindow } from "../../frame/window";
import { plural } from "../format";
import { ServerMark } from "../icons";
import { Badge, Button, Rows, ScreenHead } from "../ui";
import { BOTS_VERSION, SERVERS } from "../world/jobs";
import { useWorld } from "../world/world";

export function Servers() {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const admin = world.persona === "admin";
  return (
    <div className="flex flex-col gap-3">
      <ScreenHead title="Servers">
        {admin ? (
          <Button onClick={() => note(`Adding a server: ${NOT_HERE.toLowerCase()}`)}>
            <PlusIcon aria-hidden />
            Add a server
          </Button>
        ) : null}
      </ScreenHead>
      <p className="text-muted-foreground">
        Where your bots can play.{admin ? null : " An admin keeps this list."}
      </p>
      <Rows>
        {SERVERS.map((server) => {
          const matches = server.version === BOTS_VERSION;
          const bots = world.bots.filter((bot) => bot.server === server.id).length;
          return (
            <li key={server.id} className="flex flex-wrap items-center gap-x-3 gap-y-2 p-3">
              <ServerMark id={server.id} size="size-11" />
              <div className="flex min-w-0 flex-1 basis-52 flex-col gap-0.5">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-semibold">{server.name}</span>
                  <Badge strong={server.preset}>
                    {server.preset ? `${server.name} preset` : "No preset"}
                  </Badge>
                </div>
                <span className="truncate">{server.motd}</span>
                <span className="text-[0.8rem] text-muted-foreground">
                  {server.address === null ? "Address from the preset" : server.address}
                  {" · "}
                  {bots === 0 ? "none of your bots" : plural(bots, "of your bots", "of your bots")}
                </span>
              </div>
              <div className="flex w-36 shrink-0 flex-col gap-0.5">
                <span className="font-mono text-xs">{server.ping} ms</span>
                <span
                  className={`text-[0.8rem] ${matches ? "text-muted-foreground" : "text-warning"}`}
                >
                  {matches
                    ? `${server.version}, matches`
                    : `Runs ${server.version}, your bots run ${BOTS_VERSION}`}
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
