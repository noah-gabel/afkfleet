// A machine's page beyond its bots: what's wrong with it and what to do, what it is, and how it's switched off for
// good and its bots freed for another one.
import { ScrollTextIcon, TriangleAlertIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Confirm } from "../d9/Confirm";
import { useAppWindow } from "../frame/window";
import { plural } from "../shared/format";
import { EventTimeline } from "../shared/screens/EventTimeline";
import { Button, Panel } from "../shared/ui";
import { botsOn } from "../shared/world/machines";
import { useWorld } from "../shared/world/world";
import type { NowMachine } from "./machines";
import { readNow, setNow, useNow } from "./now";

/** So many of the latest things that happened to it stand on its page. */
const LATEST = 5;

export function MachineTrouble({ machine }: { machine: NowMachine }) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const [asked, setAsked] = useState(false);
  const { name, state, until, soon } = machine;
  const bots = botsOn(world, machine);
  if (state === "online") {
    return soon === null ? null : (
      <Alert title={`Its certificate ends in ${soon} days`}>
        It didn't renew itself, as it should. After {until} it can't connect and its bots stop.
        Update afkfleet on it: then it renews at once.
      </Alert>
    );
  }
  if (state === "offline") {
    return (
      <Alert title="It doesn't answer">
        {bots.length === 0
          ? "Look whether the computer is on."
          : "Its bots wait until it's back, then go on by themselves. Nothing is lost. Look whether the computer is on."}
      </Alert>
    );
  }
  if (state === "expired") {
    return (
      <Alert title="Its certificate has ended">
        It can't connect any more, so its bots wait. Switch it off for good below, free its bots,
        and add the computer again as a new machine.
      </Alert>
    );
  }
  const free = () => {
    for (const bot of bots) {
      act({
        type: "bot-is",
        bot: bot.name,
        change: {
          agent: "machine-1",
          hitch: undefined,
          ...(bot.state === "waiting"
            ? { state: "starting" as const, since: world.clock, settlesAt: world.clock + 30 }
            : {}),
        },
        phrase: `moved ${bot.name} from ${name} to machine-1`,
      });
    }
    setNow({ machines: { ...readNow().machines, [name]: "released" } });
    note(`${plural(bots.length, "bot")} moved to another machine.`);
    setAsked(false);
  };
  return (
    <Alert
      title="It's switched off for good"
      button={
        state === "released" || bots.length === 0 ? null : (
          <Button data-name="free-bots" size="sm" onClick={() => setAsked(true)}>
            Free its bots
          </Button>
        )
      }
      asked={
        asked ? (
          <Confirm
            name="free-confirm"
            yes="It's off, free them"
            onNo={() => setAsked(false)}
            onYes={free}
          >
            Is {name} really off, or is afkfleet stopped on it? Only you can know. If it still runs,
            the same account plays twice and its server may ban it.
          </Confirm>
        ) : null
      }
    >
      {state === "released" || bots.length === 0
        ? "It can't come back. Add the computer again if you want it in the fleet."
        : "It can't come back. Its bots still belong to it and wait, so that no account plays twice. Once you know that it's off, free them for another machine."}
    </Alert>
  );
}

function Alert({
  title,
  button = null,
  asked = null,
  children,
}: {
  title: string;
  button?: ReactNode;
  asked?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div
      role="status"
      data-name="machine-trouble"
      className="flex flex-wrap items-start gap-x-3 gap-y-2 surface-alert"
    >
      <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <p className="flex min-w-0 flex-1 basis-56 flex-col gap-0.5">
        <span className="font-semibold">{title}</span>
        <span>{children}</span>
      </p>
      {button}
      {asked}
    </div>
  );
}

/** What it is, and the way out of the fleet. */
export function AboutMachine({ machine }: { machine: NowMachine }) {
  const { world, act } = useWorld();
  const { machines } = useNow();
  const [asked, setAsked] = useState(false);
  const { name, state, room, by, addedOn, until, version } = machine;
  const many = botsOn(world, machine).length;
  const isOff = state === "off" || state === "released";
  const rows: readonly (readonly [string, string])[] = [
    ["Runs", `afkfleet ${version}`],
    ["Has room for", `${room} bots`],
    ["Added", `${addedOn}, by ${by}`],
    ...(isOff
      ? []
      : [
          [
            "Certificate",
            state === "expired" ? `Ended on ${until}` : `Until ${until}, renews itself`,
          ] as const,
        ]),
  ];
  return (
    <Panel
      name="about-machine"
      title="About it"
      aside={
        isOff ? null : (
          <Button
            data-name="machine-off"
            variant="outline"
            size="sm"
            onClick={() => setAsked(!asked)}
          >
            Switch it off for good
          </Button>
        )
      }
    >
      <div className="flex flex-col gap-3">
        {asked ? (
          <Confirm
            name="machine-off-confirm"
            yes="Switch it off"
            onNo={() => setAsked(false)}
            onYes={() => {
              setNow({ machines: { ...machines, [name]: "off" } });
              for (const bot of botsOn(world, machine)) {
                if (bot.state !== "stopped") {
                  act({
                    type: "bot-is",
                    bot: bot.name,
                    change: { state: "waiting", hitch: "machine-gone", since: world.clock },
                  });
                }
              }
              act({ type: "machine-off", machine: name });
              setAsked(false);
            }}
          >
            {name} can never come back with the key it has.
            {many === 0
              ? ""
              : many === 1
                ? " Its bot stops and waits until you free it."
                : ` Its ${many} bots stop and wait until you free them.`}
          </Confirm>
        ) : null}
        <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-1.5">
          {rows.map(([what, is]) => (
            <div key={what} className="contents">
              <dt className="text-muted-foreground">{what}</dt>
              <dd>{is}</dd>
            </div>
          ))}
        </dl>
      </div>
    </Panel>
  );
}

/** What happened to it lately. */
export function MachineEvents({ name }: { name: string }) {
  const { world } = useWorld();
  const all = world.events.filter(
    (event) => event.subject === name || event.phrase.split(/[\s,.]/).includes(name),
  );
  return all.length === 0 ? null : (
    <section data-name="machine-events" aria-label="What happened" className="flex flex-col gap-2">
      <h2 className="flex items-center gap-2 type-section">
        <ScrollTextIcon aria-hidden className="size-4 text-muted-foreground" />
        What happened
      </h2>
      <EventTimeline events={all.slice(0, LATEST)} />
    </section>
  );
}
