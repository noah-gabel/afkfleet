// Admin → Machines: the computers the bots run on, and a page for each (D8-8). That page says how it's doing,
// which bots it has, and whether it can run Bedrock bots: what that costs in memory, and where the guide is.
import { ChevronRightIcon, ExternalLinkIcon, TriangleAlertIcon } from "lucide-react";
import { useAppWindow } from "../../frame/window";
import { stateOf } from "../bot/state";
import { plural, span } from "../format";
import { BotTile } from "../icons";
import { useShell } from "../shell";
import { Button, EditionMark, Panel, Rows, ScreenTitle, StatusLine } from "../ui";
import {
  BACK_IN,
  botsOn,
  carriedOn,
  EACH_TAKES,
  FIRST_TAKES,
  type Machine,
  machinesOf,
  takes,
} from "../world/machines";
import { useWorld } from "../world/world";
import { BotRow } from "./PersonSheet";

function Online({ machine }: { machine: Machine }) {
  return (
    <StatusLine tone={machine.isOnline ? "success" : "destructive"}>
      {machine.isOnline ? "Online" : "Offline"}
    </StatusLine>
  );
}

/** How long it has been so. */
const sinceWords = ({ isOnline, since }: Machine, clock: number): string =>
  isOnline ? `For ${span(clock - since)}` : `Last seen ${span(clock - since)} ago`;

export function Machines() {
  const { world } = useWorld();
  const { openMachine } = useShell();
  return (
    <>
      <p className="text-muted-foreground">The computers the bots run on.</p>
      <Rows>
        {machinesOf(world).map((machine) => {
          const bots = botsOn(world, machine);
          return (
            <li data-name="machine-row" key={machine.name} data-key={machine.name}>
              <button
                type="button"
                data-name="open-machine"
                aria-label={`Open ${machine.name}`}
                onClick={() => openMachine(machine.name)}
                className="flex w-full items-center gap-3 p-3 text-left -outline-offset-2 hover:bg-accent"
              >
                <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                  <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
                    <span className="font-mono font-semibold">{machine.name}</span>
                    <Online machine={machine} />
                  </span>
                  <span className="text-note text-muted-foreground">
                    {bots.length === 0 ? "No bot" : plural(bots.length, "bot")}
                    {machine.isOnline || bots.length === 0
                      ? ""
                      : bots.length === 1
                        ? ", which waits for it"
                        : ", which wait for it"}
                    {machine.hasBedrock ? " · Can run Bedrock bots" : " · Java bots only"}
                  </span>
                </span>
                <span className="text-note text-muted-foreground">
                  {sinceWords(machine, world.clock)}
                </span>
                <ChevronRightIcon aria-hidden className="size-4 text-muted-foreground" />
              </button>
            </li>
          );
        })}
      </Rows>
    </>
  );
}

export function MachinePage({ name }: { name: string }) {
  const { world } = useWorld();
  const machine = machinesOf(world).find((one) => one.name === name);
  if (machine === undefined) {
    return null;
  }
  const bots = botsOn(world, machine);
  return (
    <div data-name="machine" className="flex flex-col gap-cards">
      <div className="flex flex-col gap-1">
        <div className="flex min-h-8 flex-wrap items-center gap-x-3 gap-y-1">
          <ScreenTitle className="font-mono">{machine.name}</ScreenTitle>
          <Online machine={machine} />
        </div>
        <p className="text-note text-muted-foreground">
          {sinceWords(machine, world.clock)} · afkfleet {machine.version}
        </p>
      </div>
      {machine.isOnline ? null : (
        <div
          role="status"
          data-name="machine-offline"
          className="flex items-start gap-2 surface-alert"
        >
          <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
          <p className="min-w-0 flex-1">
            Its bots wait until it's back, then go on by themselves. Nothing is lost. Look whether
            the computer is on.
          </p>
        </div>
      )}
      <Bedrock machine={machine} />
      <Panel name="machine-bots" title={bots.length === 0 ? "No bot runs on it" : "Its bots"}>
        {bots.length === 0 ? (
          <p className="text-muted-foreground">
            A new bot goes to the machine that has the most room.
          </p>
        ) : (
          <Rows within>
            {bots.map((bot) => {
              const { word, tone } = stateOf(bot);
              return (
                <BotRow key={bot.name} bot={bot.name}>
                  <BotTile name={bot.name} colour={bot.tile} />
                  <span className="flex min-w-0 flex-1 flex-wrap items-center gap-x-2 gap-y-1">
                    <span className="truncate font-mono font-semibold">{bot.name}</span>
                    <EditionMark edition={bot.edition} />
                  </span>
                  <StatusLine tone={tone} bare>
                    {word}
                  </StatusLine>
                </BotRow>
              );
            })}
          </Rows>
        )}
      </Panel>
    </div>
  );
}

/** Whether it can run Bedrock bots, what that costs it, and what there is to do. */
function Bedrock({ machine }: { machine: Machine }) {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const { now, lost } = carriedOn(world, machine);
  if (!machine.hasBedrock) {
    return (
      <Panel name="machine-bedrock" title="It can't run Bedrock bots">
        <div className="flex flex-col gap-3">
          <p>
            They need one more program beside afkfleet on this machine. It takes about {FIRST_TAKES}{" "}
            MB of memory with the first Bedrock bot, and about {EACH_TAKES} MB more for each other
            one. Java bots don't need it.
          </p>
          <Button
            data-name="bedrock-guide"
            variant="outline"
            className="self-start"
            onClick={() => note("The guide opens in your browser.")}
          >
            <ExternalLinkIcon aria-hidden />
            How to set it up
          </Button>
        </div>
      </Panel>
    );
  }
  return (
    <Panel
      name="machine-bedrock"
      title="It can run Bedrock bots"
      aside={
        <StatusLine tone={lost > 0 ? "warning" : "success"}>
          {lost > 0 ? "Restarting" : "Running"}
        </StatusLine>
      }
    >
      <p className="min-h-[2lh]">
        {lost > 0
          ? `What carries them fell over and took ${plural(lost, "bot")} along. It's back in ${BACK_IN}, and ${lost === 1 ? "the bot comes" : "the bots come"} back by ${lost === 1 ? "itself" : "themselves"}.`
          : now === 0
            ? `None runs on it now. The first takes ${takes(1)} of memory, each other one about ${EACH_TAKES} MB more.`
            : `${now === 1 ? "One runs" : `${now} run`} on it now and ${now === 1 ? "takes" : "take"} ${takes(now)} of memory. Each other one takes about ${EACH_TAKES} MB more.`}
      </p>
    </Panel>
  );
}
