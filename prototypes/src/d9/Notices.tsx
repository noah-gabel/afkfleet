// What came with an update of afkfleet, on the admin's Servers screen until they've read it: a newer
// version of a preset, or a first one. In C a value the fleet has changed is never overwritten: the
// notice leads to where the admin decides.
import { PackageIcon } from "lucide-react";
import { plural, timeOfDay } from "../shared/format";
import { useShell } from "../shared/shell";
import { Button } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import { inWords, type Notice } from "../shared/world/presets";
import { isBehind } from "../shared/world/servers";
import { useWorld } from "../shared/world/world";
import { RestartAll } from "./RestartAll";
import { detailsScreen } from "./screens";
import { OpenQuestion } from "./VersionCheck";
import { botsOn, broughtBy, presetsOf, stoppedOn, together } from "./words";

export function Notices() {
  const { world } = useWorld();
  return presetsOf(world).notices.map((notice) => <News key={notice.id} notice={notice} />);
}

function News({ notice: { id, server, what, version, at } }: { notice: Notice }) {
  const { world, act } = useWorld();
  const { openServer } = useShell();
  const { servers } = presetsOf(world);
  const { came, asks, details } = servers[server];
  const { name } = serverOf(server);
  const behind = botsOn(world, server)
    .filter((bot) => isBehind(world, bot))
    .map((bot) => bot.name);
  // The alert above has the button for those whose job stopped.
  const stopped = stoppedOn(world, server).map(({ bot }) => bot.name);
  return (
    <section
      data-name="preset-news"
      data-key={`news ${server}`}
      aria-label={`News about the ${name} preset`}
      className="flex flex-col gap-2.5 surface-card pad-card"
    >
      <div className="flex items-start gap-3">
        <PackageIcon aria-hidden className="mt-0.5 size-4.5 shrink-0 text-primary" />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <h2 className="type-section">
            {what === "appeared"
              ? `${name} has a preset now`
              : `Version ${version} of the ${name} preset is here`}
          </h2>
          <p>
            It came with afkfleet's update at {timeOfDay(at)}.{" "}
            {what === "appeared" && came.length > 0 && asks.length === 0
              ? `Everyone can switch it on, for ${together(broughtBy(details))} there.`
              : came.length > 0
                ? `New in it: ${together(came.map(inWords))}.`
                : asks.length === 0
                  ? "Your fleet's own values say the same."
                  : null}
          </p>
          {asks.length === 0 ? null : (
            <p className="font-semibold">
              {plural(asks.length, "value")} of your fleet's own{" "}
              {asks.length === 1 ? "says" : "say"} something else, and{" "}
              {asks.length === 1 ? "stays" : "stay"} until you decide.
            </p>
          )}
          {behind.length === 0 ? null : (
            <p>
              {together(behind)} {behind.length === 1 ? "takes" : "take"} it at{" "}
              {behind.length === 1 ? "its" : "their"} next start.
            </p>
          )}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {asks.length === 0 ? null : (
          <Button data-name="decide" onClick={() => openServer?.(detailsScreen(server))}>
            Decide
          </Button>
        )}
        <RestartAll names={behind.filter((bot) => !stopped.includes(bot))} />
        <Button
          data-name="got-it"
          variant="ghost"
          size="sm"
          onClick={() => act({ type: "read-notice", id })}
        >
          Got it
        </Button>
      </div>
      {behind.length === 0 ? null : (
        <OpenQuestion>
          whether running bots take a new version at once, at their next start as here, or when an
          admin says so.
        </OpenQuestion>
      )}
    </section>
  );
}
