// "What friends see", option B: the page itself is what's edited. Everything stands where a friend finds it, a press
// on a part opens what can be changed about it beside, and a dashed place adds one.
import { ChevronLeftIcon, ChevronRightIcon, PlusIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { ControlField } from "../d3/a/Controls";
import { useIsCompact } from "../frame/window";
import { Sheet } from "../shared/Sheet";
import { Button, cx } from "../shared/ui";
import { KindSheet, RemovePart, taskName } from "./Friends";
import { AddButton } from "./fields";
import { ACTION_ICONS } from "./icons";
import { type FormOf, PartForm } from "./PartForm";
import {
  addAction,
  addCounts,
  addSays,
  addSetting,
  isSamePart,
  orderPart,
  type Part,
  settingsIn,
} from "./parts";
import { InTheList, JobCardView, sampleOf } from "./preview";
import { isTask, type Made } from "./types";

const TITLES: Readonly<Record<Part["is"], string>> = {
  basics: "The basics",
  setting: "This setting",
  action: "This quick action",
  says: "This line",
  counts: "This number",
  tasks: "What may run beside it",
};

export function OnPage({ onNewTask, ...form }: FormOf & { onNewTask: () => void }) {
  const { made, change, bot } = form;
  const [part, setPart] = useState<Part>({ is: "basics" });
  const [open, setOpen] = useState(false);
  const [adding, setAdding] = useState(false);
  const isCompact = useIsCompact();
  const pick = (next: Part) => {
    setPart(next);
    setOpen(true);
  };
  const add = (added: { made: Made; part: Part }) => {
    change(() => added.made);
    pick(added.part);
  };
  const press = (one: Part, label: string, children: ReactNode, fill = true) => (
    <Pressed
      key={"key" in one ? `${one.is} ${one.key}` : one.is}
      label={label}
      fill={fill}
      chosen={isSamePart(part, one)}
      onPress={() => pick(one)}
    >
      {children}
    </Pressed>
  );
  const task = isTask(made);
  const inspector = (
    <>
      <PartForm {...form} part={part} onPart={setPart} />
      {part.is === "tasks" ? (
        <AddButton name="make-task" onClick={onNewTask}>
          Make a background task of your own
        </AddButton>
      ) : null}
      <div className="flex flex-wrap gap-2 empty:hidden">
        {"key" in part ? <Order {...form} part={part} /> : null}
        <RemovePart
          {...form}
          part={part}
          onGone={() => {
            setPart({ is: "basics" });
            setOpen(false);
          }}
        />
      </div>
    </>
  );
  return (
    <div
      className={cx(
        "grid items-start gap-cards",
        !isCompact && "grid-cols-[minmax(0,1fr)_minmax(19rem,24rem)]",
      )}
    >
      <div data-name="built-page" className="flex min-w-0 flex-col gap-5 surface-quiet p-4">
        <Place title={task ? "Where it's switched on" : "In the list of jobs"}>
          {press({ is: "basics" }, "The basics", <InTheList made={made} />)}
        </Place>
        <Place title="While somebody sets it up">
          {settingsIn(made).map((one) =>
            press(
              { is: "setting", key: one.key },
              `The setting ${one.label}`,
              <ControlField
                bot={bot}
                control={one}
                value={made.starts[one.key] ?? null}
                next="Next"
                onChange={() => {}}
              />,
            ),
          )}
          <Dashed name="add-setting" onPress={() => setAdding(true)}>
            A setting
          </Dashed>
        </Place>
        <Place title="On the bot's page">
          <JobCardView
            made={made}
            bot={bot}
            says={
              <span className="flex flex-col gap-1">
                {task
                  ? null
                  : made.says.map((one) =>
                      press({ is: "says", key: one.key }, `The line ${one.text}`, sampleOf(one)),
                    )}
                {task ? null : (
                  <Dashed name="add-says" onPress={() => add(addSays(made))}>
                    A line
                  </Dashed>
                )}
              </span>
            }
            numbers={
              <span className="flex flex-wrap items-stretch gap-2">
                {made.counts.map((one) =>
                  press(
                    { is: "counts", key: one.key },
                    `The number ${one.label}`,
                    <span className="flex flex-col">
                      <span className="text-note text-muted-foreground">
                        {one.label === "" ? "No name yet" : one.label}
                      </span>
                      <span className="type-value">{one.is === "money" ? "124,8K" : "96"}</span>
                    </span>,
                    false,
                  ),
                )}
                <Dashed name="add-counts" fill={false} onPress={() => add(addCounts(made))}>
                  A number
                </Dashed>
              </span>
            }
          />
          {task ? null : (
            <div className="flex flex-col gap-2 surface-card pad-card">
              <span className="type-section">Background tasks</span>
              {press(
                { is: "tasks" },
                "What may run beside it",
                made.tasks.length === 0 ? "None" : made.tasks.map(taskName).join(", "),
              )}
            </div>
          )}
          {task ? null : (
            <div className="flex flex-col gap-2 surface-card pad-card">
              <span className="type-section">Quick actions</span>
              <span className="flex flex-wrap items-center gap-2">
                {made.actions.map((one) => {
                  const { Icon } = ACTION_ICONS[one.icon];
                  return press(
                    { is: "action", key: one.key },
                    `The quick action ${one.label}`,
                    <span className="flex h-7 items-center gap-1.5 rounded-lg border control-plain px-2.5 text-note font-semibold">
                      <Icon aria-hidden className="size-3.5" />
                      {one.label === "" ? "No name yet" : one.label}
                    </span>,
                    false,
                  );
                })}
                <Dashed name="add-action" fill={false} onPress={() => add(addAction(made))}>
                  A quick action
                </Dashed>
              </span>
            </div>
          )}
        </Place>
      </div>
      {isCompact ? (
        open ? (
          <Sheet name="part-sheet" title={TITLES[part.is]} onClose={() => setOpen(false)}>
            {inspector}
          </Sheet>
        ) : null
      ) : (
        <section
          data-name="inspector"
          aria-label={TITLES[part.is]}
          className="sticky top-0 flex min-w-0 flex-col gap-3 surface-card pad-card"
        >
          <h2 className="type-section">{TITLES[part.is]}</h2>
          {inspector}
        </section>
      )}
      {adding ? (
        <KindSheet
          onClose={() => setAdding(false)}
          onPick={(kind) => {
            setAdding(false);
            add(addSetting(made, kind));
          }}
        />
      ) : null}
    </div>
  );
}

function Place({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-3.5">
      <h2 className="text-note font-semibold text-muted-foreground">{title}</h2>
      {children}
    </section>
  );
}

/** A part of the page that opens beside it when it's pressed; what's in it does nothing here. */
function Pressed({
  label,
  chosen,
  fill,
  onPress,
  children,
}: {
  label: string;
  chosen: boolean;
  fill: boolean;
  onPress: () => void;
  children: ReactNode;
}) {
  return (
    <span className={cx("relative block", fill ? "w-full" : "w-fit")}>
      <span inert className="block">
        {children}
      </span>
      <button
        type="button"
        data-name="page-part"
        aria-label={label}
        aria-pressed={chosen}
        onClick={onPress}
        className={cx(
          "absolute -inset-1.5 rounded-lg border-2 hover:border-input",
          chosen ? "border-primary!" : "border-transparent",
        )}
      />
    </span>
  );
}

function Dashed({
  name,
  fill = true,
  onPress,
  children,
}: {
  name: string;
  fill?: boolean;
  onPress: () => void;
  children: string;
}) {
  return (
    <button
      type="button"
      data-name={name}
      onClick={onPress}
      className={cx(
        "flex min-h-8 items-center justify-center gap-1.5 rounded-lg border border-dashed border-input px-2.5 text-note font-semibold text-muted-foreground motion-fade hover:bg-accent hover:text-foreground",
        fill && "w-full",
      )}
    >
      <PlusIcon aria-hidden className="size-3.5" />
      {children}
    </button>
  );
}

/** Earlier or later among its like. */
function Order({ made, change, part }: FormOf & { part: Extract<Part, { key: string }> }) {
  const all = {
    setting: settingsIn(made),
    action: made.actions,
    says: made.says,
    counts: made.counts,
  }[part.is] as readonly { key: string }[];
  const keys = all.map(({ key }) => key);
  const at = keys.indexOf(part.key);
  const move = (by: number) => {
    const next = keys.filter((key) => key !== part.key);
    next.splice(at + by, 0, part.key);
    change((one) => orderPart(one, part.is, next));
  };
  return keys.length < 2 ? null : (
    <>
      <Button
        variant="outline"
        size="icon"
        aria-label="Earlier"
        disabled={at === 0}
        onClick={() => move(-1)}
      >
        <ChevronLeftIcon aria-hidden className="rotate-90" />
      </Button>
      <Button
        variant="outline"
        size="icon"
        aria-label="Later"
        disabled={at === keys.length - 1}
        onClick={() => move(1)}
      >
        <ChevronRightIcon aria-hidden className="rotate-90" />
      </Button>
    </>
  );
}
