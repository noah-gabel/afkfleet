// "What friends see", option A: every part of the job in one list, each opens in a window of its own, and the live
// preview stands beside.
import { HashIcon, MessageSquareTextIcon } from "lucide-react";
import { useState } from "react";
import { Help } from "../shared/Help";
import { Sheet } from "../shared/Sheet";
import { Button, Panel } from "../shared/ui";
import { AddButton, Nothing, Ordered } from "./fields";
import { ACTION_ICONS, CONTROL_ICONS } from "./icons";
import { Basics, type FormOf, PartForm, TasksForm } from "./PartForm";
import {
  actionWants,
  addAction,
  addCounts,
  addSays,
  addSetting,
  orderPart,
  type Part,
  settingsIn,
  settingWants,
  usesOf,
  withoutPart,
} from "./parts";
import { Preview, sampleOf } from "./preview";
import { shelvedOf } from "./shelf";
import { isTask, type Made } from "./types";
import { KINDS, type Kind, runsWords, valueWords } from "./words";

const TITLES: Readonly<Record<Part["is"], string>> = {
  basics: "The basics",
  setting: "A setting",
  action: "A quick action",
  says: "What it says",
  counts: "A number of today",
  tasks: "Background tasks",
};

/** What a background task is called, ours or a made one. */
export const taskName = (id: string): string =>
  id === "payout"
    ? "Pay out"
    : id === "eat"
      ? "Eat"
      : id === "stars"
        ? "Stars to spawners"
        : (shelvedOf(id)?.now.name ?? "a task that's gone");

export function Friends({ onNewTask, ...form }: FormOf & { onNewTask: () => void }) {
  const { made, change, bot } = form;
  const [open, setOpen] = useState<Part | null>(null);
  const [adding, setAdding] = useState(false);
  const add = (added: { made: Made; part: Part }) => {
    change(() => added.made);
    setOpen(added.part);
  };
  const task = isTask(made);
  return (
    <div className="grid items-start gap-cards @min-[44rem]/maker:grid-cols-[minmax(0,1fr)_minmax(17rem,22rem)]">
      <div className="flex min-w-0 flex-col gap-cards">
        <Panel name="maker-basics" title="The basics">
          <Basics {...form} />
        </Panel>
        <Panel
          name="maker-settings"
          title="Settings"
          aside={
            <Help about="Settings">
              What its person sets before the bot begins. The app draws each of them, so a job never
              looks like something else.
            </Help>
          }
        >
          <div className="flex flex-col gap-1">
            {settingsIn(made).length === 0 ? (
              <Nothing>None: the job begins as soon as somebody picks it.</Nothing>
            ) : (
              <Ordered
                rows={settingsIn(made).map((one) => ({
                  key: one.key,
                  Icon: CONTROL_ICONS[one.kind],
                  title: one.label === "" ? "No name yet" : one.label,
                  value: valueWords(one, made.starts[one.key] ?? null),
                  wants: settingWants(one),
                }))}
                onOpen={(key) => setOpen({ is: "setting", key })}
                onOrder={(keys) => change((one) => orderPart(one, "setting", keys))}
              />
            )}
            <AddButton name="add-setting" onClick={() => setAdding(true)}>
              Add a setting
            </AddButton>
          </div>
        </Panel>
        {task ? null : (
          <Panel name="maker-actions" title="Quick actions">
            <div className="flex flex-col gap-1">
              {made.actions.length === 0 ? (
                <Nothing>None: its page has no buttons of its own.</Nothing>
              ) : (
                <Ordered
                  rows={made.actions.map((one) => ({
                    key: one.key,
                    Icon: ACTION_ICONS[one.icon].Icon,
                    title: one.label === "" ? "No name yet" : one.label,
                    value: runsWords(one, made, taskName),
                    wants: actionWants(made, one),
                  }))}
                  onOpen={(key) => setOpen({ is: "action", key })}
                  onOrder={(keys) => change((one) => orderPart(one, "action", keys))}
                />
              )}
              <AddButton name="add-action" onClick={() => add(addAction(made))}>
                Add a quick action
              </AddButton>
            </div>
          </Panel>
        )}
        {task ? null : (
          <Panel name="maker-tasks" title="What may run beside it">
            <TasksForm {...form} />
            <div className="mt-1 rule-t pt-1.5">
              <AddButton name="make-task" onClick={onNewTask}>
                Make a background task of your own
              </AddButton>
            </div>
          </Panel>
        )}
        <Panel
          name="maker-says"
          title="While it runs"
          aside={
            <Help about="While it runs">
              The one line and the numbers on the bot's page. The script says when a line shows, and
              counts.
            </Help>
          }
        >
          <div className="flex flex-col gap-1">
            {made.says.length === 0 && made.counts.length === 0 ? (
              <Nothing>Nothing yet: the page only says that it runs.</Nothing>
            ) : null}
            {task || made.says.length === 0 ? null : (
              <Ordered
                rows={made.says.map((one) => ({
                  key: one.key,
                  Icon: MessageSquareTextIcon,
                  title: one.text === "" ? "Says nothing yet" : one.text,
                  value: sampleOf(one),
                  wants: one.text === "" ? "Write its line" : null,
                }))}
                onOpen={(key) => setOpen({ is: "says", key })}
                onOrder={(keys) => change((one) => orderPart(one, "says", keys))}
              />
            )}
            {made.counts.length === 0 ? null : (
              <Ordered
                rows={made.counts.map((one) => ({
                  key: one.key,
                  Icon: HashIcon,
                  title: one.label === "" ? "No name yet" : one.label,
                  value: one.is === "money" ? "Money, from 0 every day" : "Counts from 0 every day",
                  wants: one.label === "" ? "Give it a name" : null,
                }))}
                onOpen={(key) => setOpen({ is: "counts", key })}
                onOrder={(keys) => change((one) => orderPart(one, "counts", keys))}
              />
            )}
            <span className="flex flex-wrap gap-1">
              {task ? null : (
                <AddButton name="add-says" onClick={() => add(addSays(made))}>
                  Add a line
                </AddButton>
              )}
              <AddButton name="add-counts" onClick={() => add(addCounts(made))}>
                Add a number
              </AddButton>
            </span>
          </div>
        </Panel>
      </div>
      <div className="sticky top-0 hidden min-w-0 @min-[44rem]/maker:block">
        <Preview key={made.id} made={made} bot={bot} />
      </div>
      {adding ? (
        <KindSheet
          onClose={() => setAdding(false)}
          onPick={(kind) => {
            setAdding(false);
            add(addSetting(made, kind));
          }}
        />
      ) : null}
      {open === null ? null : (
        <PartSheet {...form} part={open} onPart={setOpen} onClose={() => setOpen(null)} />
      )}
    </div>
  );
}

/** One part in a window of its own. */
function PartSheet({
  part,
  onPart,
  onClose,
  ...form
}: FormOf & { part: Part; onPart: (part: Part) => void; onClose: () => void }) {
  return (
    <Sheet
      name="part-sheet"
      title={TITLES[part.is]}
      onClose={onClose}
      footer={
        <>
          <RemovePart {...form} part={part} onGone={onClose} />
          <Button className="flex-1" onClick={onClose}>
            Done
          </Button>
        </>
      }
    >
      <PartForm {...form} part={part} onPart={onPart} />
    </Sheet>
  );
}

/** Takes a part away; one the script still reads asks first. */
export function RemovePart({
  made,
  change,
  part,
  onGone,
}: FormOf & { part: Part; onGone: () => void }) {
  const [asks, setAsks] = useState(false);
  if (!("key" in part) || (isTask(made) && (part.key === "every" || part.key === "at"))) {
    return null;
  }
  const uses =
    part.is === "setting" ? usesOf(made, `settings.${part.key}`) : usesOf(made, `"${part.key}"`);
  const go = () => {
    onGone();
    change((one) => withoutPart(one, { is: part.is, key: part.key }));
  };
  return asks ? (
    <Button variant="destructive" onClick={go}>
      The script still uses it. Remove it
    </Button>
  ) : (
    <Button
      data-name="remove-part"
      variant="destructive"
      onClick={() => (uses === 0 ? go() : setAsks(true))}
    >
      Remove
    </Button>
  );
}

/** Which of the ten controls. The spot is the job's own, with its basics. */
export function KindSheet({
  onPick,
  onClose,
}: {
  onPick: (kind: Kind) => void;
  onClose: () => void;
}) {
  return (
    <Sheet name="kind-sheet" title="What should somebody set?" onClose={onClose}>
      <ul className="flex flex-col gap-2">
        {KINDS.map(({ kind, name, like }) => {
          const Icon = CONTROL_ICONS[kind];
          return (
            <li key={kind}>
              <button
                type="button"
                data-name="kind"
                onClick={() => onPick(kind)}
                className="flex w-full items-center gap-3 surface-choice p-3 text-left"
              >
                <Icon aria-hidden className="size-5 shrink-0 text-primary" />
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="font-semibold">{name}</span>
                  <span className="text-note text-muted-foreground">{like}</span>
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </Sheet>
  );
}
