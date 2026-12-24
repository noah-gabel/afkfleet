// For an admin: a server isn't as its preset says, and jobs there have stopped. What can be done about it
// is where the three options differ: in A and B everybody waits for a new version of afkfleet, in C the
// admin puts the value right. Once a newer version or value is there, a restart takes it.
import { TriangleAlertIcon } from "lucide-react";
import { useShell } from "../shared/shell";
import { Button } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import { misfitWords } from "../shared/world/presets";
import type { ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { RestartAll } from "./RestartAll";
import { detailsScreen } from "./screens";
import { isAnswered, presetsOf, stoppedOn, together } from "./words";

export function Outdated({
  server,
  here = false,
}: {
  server: ServerId;
  /** On the server's own screen: there's no way to it then. */
  here?: boolean;
}) {
  const { world } = useWorld();
  const { openServer, openPlace } = useShell();
  const { option, servers } = presetsOf(world);
  const stopped = stoppedOn(world, server);
  const [first] = stopped;
  if (first === undefined) {
    return null;
  }
  const { misfit } = first;
  const names = stopped.map(({ bot }) => bot.name);
  const answered = isAnswered(servers[server], misfit);
  const words = misfitWords(misfit.key).replace("this preset", "its preset");
  return (
    <div
      data-name="outdated"
      data-key={`outdated ${server}`}
      role="status"
      className="flex flex-wrap items-start gap-x-3 gap-y-2 surface-alert"
    >
      <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <div className="flex min-w-0 flex-1 basis-64 flex-col gap-0.5">
        <p className="font-semibold">
          {serverOf(server).name}: {words.charAt(0).toLowerCase()}
          {words.slice(1)}
        </p>
        <p>
          {together(names)} stopped {names.length === 1 ? "its job" : "their jobs"}.{" "}
          {answered
            ? "The newest version says something else. They take it at their next start."
            : option === "c"
              ? "Put the value right, and they go on."
              : `This waits for a new version of afkfleet${option === "b" ? ", or write a job in the Workshop" : ""}.`}
        </p>
      </div>
      {answered ? (
        <RestartAll names={names} main />
      ) : option === "c" && !here ? (
        <Button data-name="fix-it" onClick={() => openServer?.(detailsScreen(server, misfit.key))}>
          Fix it
        </Button>
      ) : option === "b" ? (
        <Button variant="outline" size="sm" onClick={() => openPlace("workshop")}>
          Open the Workshop
        </Button>
      ) : null}
    </div>
  );
}
