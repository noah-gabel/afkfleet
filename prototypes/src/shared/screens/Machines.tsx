// Admin → Machines: the computers the bots run on, and a page for each (D8-8). That page says how it's doing,
// which bots it has, and whether it can run Bedrock bots: what that costs in memory, and where the guide is.
import { ChevronRightIcon, ExternalLinkIcon, PlusIcon } from "lucide-react";
import { useState } from "react";
import { useAppWindow } from "../../frame/window";
import { AddMachine } from "../../today/AddMachine";
import { AboutMachine, MachineEvents, MachineTrouble } from "../../today/MachineParts";
import { type MachineState, type NowMachine, newsOf, useMachines } from "../../today/machines";
import { stateOf } from "../bot/state";
import { plural, span } from "../format";
import { BotTile } from "../icons";
import { useShell } from "../shell";
import { Button, EditionMark, Empty, Panel, Rows, ScreenTitle, StatusLine, type Tone } from "../ui";
import {
  BACK_IN,
  botsOn,
  carriedOn,
  EACH_TAKES,
  FIRST_TAKES,
  type Machine,
  takes,
} from "../world/machines";
import { useWorld } from "../world/world";
import { BotRow } from "./PersonSheet";

const STATES: Readonly<Record<MachineState, { word: string; tone: Tone }>> = {
  online: { word: "Online", tone: "success" },
  offline: { word: "Offline", tone: "destructive" },
  off: { word: "Switched off", tone: "neutral" },
  released: { word: "Switched off", tone: "neutral" },
  expired: { word: "Certificate ended", tone: "destructive" },
};

const State = ({ machine: { state } }: { machine: NowMachine }) => (
  <StatusLine tone={STATES[state].tone}>{STATES[state].word}</StatusLine>
);

/** How long it has been so. */
const sinceWords = ({ state, since }: NowMachine, clock: number): string =>
  state === "online"
    ? `For ${span(Math.max(1, clock - since))}`
    : state === "offline" || state === "expired"
      ? `Last seen ${span(clock - since)} ago`
      : "";

export function Machines() {
  const { world } = useWorld();
  const { openMachine } = useShell();
  const [adds, setAdds] = useState(false);
  const machines = useMachines();
  const add = (variant: "outline" | "default") => (
    <Button
      data-name="add-machine-button"
      variant={variant}
      size="sm"
      onClick={() => setAdds(true)}
    >
      <PlusIcon aria-hidden />
      Add a machine
    </Button>
  );
  return (
    <>
      {machines.length === 0 ? (
        <Empty title="No machine yet" action={add("default")}>
          Bots run on a computer that's always on. Add one, and they can start.
        </Empty>
      ) : (
        <>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-muted-foreground">The computers the bots run on.</p>
            {add("outline")}
          </div>
          <Rows>
            {machines.map((machine) => {
              const many = botsOn(world, machine).length;
              const news = newsOf(machine);
              return (
                <li data-name="machine-row" key={machine.name} data-key={machine.name}>
                  <button
                    type="button"
                    data-name="open-machine"
                    aria-label={`Open ${machine.name}`}
                    onClick={() => openMachine(machine.name)}
                    className="flex min-h-12 w-full items-center gap-3 px-3 py-2 text-left -outline-offset-2 hover:bg-accent"
                  >
                    <span className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-1">
                      <span className="font-mono font-semibold">{machine.name}</span>
                      <State machine={machine} />
                      {news === null ? null : (
                        <span className="text-note font-semibold tone-warning tone-word">
                          {news}
                        </span>
                      )}
                    </span>
                    <span className="shrink-0 text-note text-muted-foreground">
                      {many === 0 ? "No bot" : plural(many, "bot")}
                    </span>
                    <span className="w-42 shrink-0 text-right text-note text-muted-foreground">
                      {sinceWords(machine, world.clock)}
                    </span>
                    <ChevronRightIcon
                      aria-hidden
                      className="size-4 shrink-0 text-muted-foreground"
                    />
                  </button>
                </li>
              );
            })}
          </Rows>
        </>
      )}
      {adds ? (
        <AddMachine
          onClose={() => setAdds(false)}
          onOpen={(name) => {
            setAdds(false);
            openMachine(name);
          }}
        />
      ) : null}
    </>
  );
}

export function MachinePage({ name }: { name: string }) {
  const { world } = useWorld();
  const machine = useMachines().find((one) => one.name === name);
  if (machine === undefined) {
    return null;
  }
  const bots = botsOn(world, machine);
  const since = sinceWords(machine, world.clock);
  const isOn = machine.state === "online" || machine.state === "offline";
  return (
    <div data-name="machine" className="flex flex-col gap-cards">
      <div className="flex flex-col gap-1">
        <div className="flex min-h-8 flex-wrap items-center gap-x-3 gap-y-1">
          <ScreenTitle className="font-mono">{machine.name}</ScreenTitle>
          <State machine={machine} />
        </div>
        {since === "" ? null : <p className="text-note text-muted-foreground">{since}</p>}
      </div>
      <MachineTrouble machine={machine} />
      <Panel name="machine-bots" title={bots.length === 0 ? "No bot runs on it" : "Its bots"}>
        {bots.length === 0 ? (
          <p className="text-muted-foreground">
            {isOn
              ? "A new bot goes to the machine that has the most room."
              : "None can run on it any more."}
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
      {isOn ? <Bedrock machine={machine} /> : null}
      <AboutMachine machine={machine} />
      <MachineEvents name={machine.name} />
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
