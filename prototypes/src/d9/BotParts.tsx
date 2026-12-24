// What a bot's own screens say of its server's preset: which one it has, that its job met something the
// preset doesn't know, and what a person can do about it. Everybody reads the same sentence; only an admin
// gets a way to the server's details.
import { ChevronRightIcon, TriangleAlertIcon } from "lucide-react";
import { whenOf } from "../d3/a/Fault";
import { faultWords } from "../shared/bot/Problem";
import { usePreset } from "../shared/preset";
import { useShell } from "../shared/shell";
import { Button } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import { misfitWords } from "../shared/world/presets";
import { isBehind } from "../shared/world/servers";
import type { Bot, ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { CopyOut } from "./CopyOut";
import { RestartAll } from "./RestartAll";
import { detailsScreen, presetScreen } from "./screens";
import { presetsOf } from "./words";

/** On a bot's page: which preset its server has, and whether it's on for this person. */
export function PresetLine({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const state = usePreset()(bot);
  const { name } = serverOf(bot.server);
  const { runs } = presetsOf(world);
  const version = runs[bot.name]?.version;
  if (state === "none") {
    return (
      <p data-name="bot-preset" className="text-note text-muted-foreground">
        {name} has no preset
      </p>
    );
  }
  return (
    <button
      type="button"
      data-name="bot-preset"
      onClick={() => openServer?.(presetScreen(bot.server))}
      className="flex items-center gap-0.5 self-start rounded-sm text-left text-note text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
    >
      {name} preset, {state} for you
      {world.persona === "admin" && version != null ? `, version ${version}` : ""}
      <ChevronRightIcon aria-hidden className="size-3.5" />
    </button>
  );
}

/** In place of its job's fault: the server isn't as its preset says. */
export function MisfitAlert({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const fault = bot.turns?.fault;
  if (fault?.misfit === undefined) {
    return null;
  }
  const behind = isBehind(world, bot);
  const admin = world.persona === "admin";
  const { name } = serverOf(bot.server);
  const again = (
    <Button
      data-name="try-again"
      variant="outline"
      size="sm"
      onClick={() => act({ type: "again", bot: bot.name })}
    >
      Start the job again
    </Button>
  );
  return (
    <div data-name="misfit" role="status" className="flex items-start gap-2 surface-alert">
      <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <div className="flex min-w-0 flex-1 flex-col gap-2">
        <p>
          <span className="font-semibold">{faultWords(bot, world)}</span> It sells nothing until
          then, and stays online.
        </p>
        <div className="flex flex-wrap items-center gap-2">
          {behind || admin ? <MisfitFix bot={bot} variant="default" /> : null}
          {behind || admin ? null : (
            <CopyOut
              name="tell-an-admin"
              label="Copy what to tell them"
              text={`${bot.name} on ${name}: ${misfitWords(fault.misfit.key)} ${whenOf(fault.at)}, ${fault.id}`}
            />
          )}
          {behind ? null : again}
        </div>
      </div>
    </div>
  );
}

/** The one thing to do about it: take the newer version, or for an admin what the option gives them. */
export function MisfitFix({ bot, variant }: { bot: Bot; variant: "default" | "outline" }) {
  const { world } = useWorld();
  const { openServer, openPlace } = useShell();
  const misfit = bot.turns?.fault?.misfit;
  const { option } = presetsOf(world);
  if (misfit === undefined) {
    return null;
  }
  if (isBehind(world, bot)) {
    return <RestartAll names={[bot.name]} main={variant === "default"} />;
  }
  if (world.persona !== "admin" || option === "a") {
    return null;
  }
  return option === "c" ? (
    <Button
      data-name="fix-it"
      variant={variant}
      size="sm"
      onClick={() => openServer?.(detailsScreen(bot.server, misfit.key))}
    >
      Fix it
    </Button>
  ) : (
    <Button variant="outline" size="sm" onClick={() => openPlace("workshop")}>
      Write a job instead
    </Button>
  );
}

/** What can be done where a server has no preset. */
export function NoneYet({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const { openServer, openPlace } = useShell();
  const { option } = presetsOf(world);
  const admin = world.persona === "admin";
  if (option === "c") {
    return admin ? (
      <Button
        data-name="fill-in"
        variant="outline"
        size="sm"
        onClick={() => openServer?.(detailsScreen(server))}
      >
        Fill in the server's details
      </Button>
    ) : (
      <p className="text-muted-foreground">An admin can fill in the server's details.</p>
    );
  }
  return (
    <>
      <p className="text-muted-foreground">
        One can only come with a new version of afkfleet
        {option === "b" && admin ? ", or you write a job in the Workshop" : ""}.
      </p>
      {option === "b" && admin ? (
        <Button variant="outline" size="sm" onClick={() => openPlace("workshop")}>
          Open the Workshop
        </Button>
      ) : null}
    </>
  );
}
