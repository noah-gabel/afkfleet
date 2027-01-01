// A job without a script: what it does when it joins, while it's online, and after it died. Each step is a row, and
// opens in a window. It can be turned into a script when a list of steps isn't enough.
import {
  EyeIcon,
  FootprintsIcon,
  HandIcon,
  type LucideIcon,
  MessageSquareIcon,
  MousePointerClickIcon,
  MoveUpIcon,
  RefreshCwIcon,
  RotateCwIcon,
  SquareIcon,
  SwordsIcon,
} from "lucide-react";
import { useState } from "react";
import { NumberField } from "../d3/shared/fields";
import { Sheet } from "../shared/Sheet";
import { Button, Panel, Segmented } from "../shared/ui";
import { AddButton, Line, Nothing, Ordered, TextField } from "./fields";
import { newStep } from "./ours";
import type { FormOf } from "./PartForm";
import type { Steps as Lists, Step, StepKind } from "./types";
import { STEP_NAMES, stepWords } from "./words";

const ICONS: Readonly<Record<StepKind, LucideIcon>> = {
  look: EyeIcon,
  "look-around": RotateCwIcon,
  jump: MoveUpIcon,
  sneak: FootprintsIcon,
  swing: HandIcon,
  use: MousePointerClickIcon,
  hold: MousePointerClickIcon,
  attack: SwordsIcon,
  slot: SquareIcon,
  say: MessageSquareIcon,
};
const KINDS = Object.keys(ICONS) as StepKind[];
type When = keyof Lists;
const PLACES: readonly { when: When; title: string; none: string }[] = [
  { when: "join", title: "When it joins", none: "Nothing: it just stands there." },
  { when: "online", title: "While it's online", none: "Nothing." },
  { when: "respawn", title: "After it died and is back", none: "Nothing." },
];

/** How often a step comes round, in a few words. */
const oftenWords = ({ every, more, chance }: Step): string =>
  `every ${every}${more === 0 ? "" : ` to ${every + more}`} s${chance === 100 ? "" : `, ${chance} % of the time`}`;

export function StepsRoom({ made, change, onTurn }: FormOf & { onTurn: () => void }) {
  const [open, setOpen] = useState<{ when: When; id: number } | null>(null);
  const [adding, setAdding] = useState<When | null>(null);
  const shown = open === null ? undefined : made.steps[open.when].find(({ id }) => id === open.id);
  const put = (when: When, steps: readonly Step[]) =>
    change((one) => ({ ...one, steps: { ...one.steps, [when]: steps } }));
  const set = (more: Partial<Step>) => {
    if (open !== null) {
      put(
        open.when,
        made.steps[open.when].map((one) => (one.id === open.id ? { ...one, ...more } : one)),
      );
    }
  };
  const all = [...made.steps.join, ...made.steps.online, ...made.steps.respawn];
  return (
    <div className="flex max-w-[44rem] flex-col gap-cards">
      {PLACES.map(({ when, title, none }) => (
        <Panel key={when} name={`steps-${when}`} title={title}>
          <div className="flex flex-col gap-1">
            {made.steps[when].length === 0 ? (
              <Nothing>{none}</Nothing>
            ) : (
              <Ordered
                rows={made.steps[when].map((one) => ({
                  key: `${one.id}`,
                  Icon: ICONS[one.does],
                  title: stepWords(one),
                  value: when === "online" ? oftenWords(one) : "",
                  wants: one.does === "say" && one.text.trim() === "" ? "Write its text" : null,
                }))}
                onOpen={(id) => setOpen({ when, id: Number(id) })}
                onOrder={(keys) =>
                  put(
                    when,
                    made.steps[when].toSorted(
                      (one, other) => keys.indexOf(`${one.id}`) - keys.indexOf(`${other.id}`),
                    ),
                  )
                }
              />
            )}
            <AddButton name={`add-step-${when}`} onClick={() => setAdding(when)}>
              Add a step
            </AddButton>
          </div>
        </Panel>
      ))}
      <div className="flex flex-wrap items-center gap-3 px-1">
        <p className="min-w-0 flex-1 basis-60 text-muted-foreground">
          A script can do everything else: read the chat, press in menus, count.
        </p>
        <Button data-name="turn-into-script" variant="outline" onClick={onTurn}>
          <RefreshCwIcon aria-hidden />
          Turn it into a script
        </Button>
      </div>
      {adding === null ? null : (
        <Sheet name="step-kinds" title="What should it do?" onClose={() => setAdding(null)}>
          <ul className="flex flex-col gap-1.5">
            {KINDS.map((kind) => {
              const Icon = ICONS[kind];
              return (
                <li key={kind}>
                  <button
                    type="button"
                    data-name="step-kind"
                    onClick={() => {
                      const id = Math.max(0, ...all.map((one) => one.id)) + 1;
                      put(adding, [...made.steps[adding], newStep(id, kind)]);
                      setAdding(null);
                      setOpen({ when: adding, id });
                    }}
                    className="flex w-full items-center gap-3 surface-choice px-3 py-2.5 text-left font-semibold"
                  >
                    <Icon aria-hidden className="size-4.5 shrink-0 text-primary" />
                    {STEP_NAMES[kind]}
                  </button>
                </li>
              );
            })}
          </ul>
        </Sheet>
      )}
      {open === null || shown === undefined ? null : (
        <Sheet
          name="step-sheet"
          title={STEP_NAMES[shown.does]}
          onClose={() => setOpen(null)}
          footer={
            <>
              <Button
                variant="destructive"
                onClick={() => {
                  setOpen(null);
                  put(
                    open.when,
                    made.steps[open.when].filter(({ id }) => id !== open.id),
                  );
                }}
              >
                Remove
              </Button>
              <Button className="flex-1" onClick={() => setOpen(null)}>
                Done
              </Button>
            </>
          }
        >
          <StepForm step={shown} isTimed={open.when === "online"} set={set} />
        </Sheet>
      )}
    </div>
  );
}

function StepForm({
  step,
  isTimed,
  set,
}: {
  step: Step;
  isTimed: boolean;
  set: (more: Partial<Step>) => void;
}) {
  const fields = () => {
    switch (step.does) {
      case "look":
      case "look-around":
        return (
          <>
            <NumberField
              label={step.does === "look" ? "Left or right" : "At most so far aside"}
              unit="°"
              value={step.yaw}
              min={step.does === "look" ? -180 : 0}
              max={180}
              step={5}
              onChange={(yaw) => set({ yaw })}
            />
            <NumberField
              label={step.does === "look" ? "Up or down" : "At most so far up or down"}
              unit="°"
              value={step.pitch}
              min={step.does === "look" ? -90 : 0}
              max={90}
              step={5}
              onChange={(pitch) => set({ pitch })}
            />
          </>
        );
      case "sneak":
      case "hold":
        return (
          <Line label="What">
            <Segmented
              label="What"
              values={[
                { value: "on", label: "Begin" },
                { value: "off", label: "Stop" },
              ]}
              value={step.on ? "on" : "off"}
              onChange={(next) => set({ on: next === "on" })}
            />
          </Line>
        );
      case "slot":
        return (
          <NumberField
            label="Which slot"
            unit="of 9"
            value={step.slot}
            min={1}
            max={9}
            onChange={(slot) => set({ slot })}
          />
        );
      case "say":
        return (
          <TextField
            label="What it writes"
            mono
            most={200}
            value={step.text}
            placeholder="/home farm"
            onChange={(text) => set({ text })}
          />
        );
      default:
        return null;
    }
  };
  return (
    <>
      {fields()}
      {isTimed ? (
        <>
          <NumberField
            label="Every"
            unit="seconds"
            value={step.every}
            min={1}
            max={3_600}
            step={5}
            onChange={(every) => set({ every })}
          />
          <NumberField
            label="And up to so much longer, by chance"
            unit="seconds"
            value={step.more}
            min={0}
            max={3_600}
            step={5}
            onChange={(more) => set({ more })}
          />
          <NumberField
            label="How likely, when it's due"
            unit="%"
            value={step.chance}
            min={1}
            max={100}
            step={10}
            onChange={(chance) => set({ chance })}
          />
        </>
      ) : null}
    </>
  );
}
