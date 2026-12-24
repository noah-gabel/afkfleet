// Option B, "Templates with settings": a bot runs one template, others in the background, and a few as
// buttons. All of them come out of the same kind of list, open the same kind of form, and look the same
// while they run.

import { PlusIcon, SlidersHorizontalIcon } from "lucide-react";
import { useState } from "react";
import { useAppWindow, useTip } from "../../frame/window";
import type { Activity } from "../../shared/activity";
import { LastPayout } from "../../shared/bot/LastPayout";
import { openProblem, Problem } from "../../shared/bot/Problem";
import { isHere } from "../../shared/bot/state";
import { amount, capital, count, countdown, money } from "../../shared/format";
import { Moves } from "../../shared/motion/Moves";
import { NoPreset, PresetOff } from "../../shared/PresetOff";
import { usePreset } from "../../shared/preset";
import { Button, cx, Panel, Switch } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import type { TemplateSetup, Values } from "../own";
import { CardActions } from "../shared/CardActions";
import { Counters, Doing, TaskProblem } from "../shared/Doing";
import { NowButton } from "../shared/NowButton";
import { SetUpLike, SetUpLikeNote } from "../shared/SetUpLike";
import { setupOf, useSetup } from "../shared/useSetup";
import { doingLine, lower, notOnline, TASKS, tallyOf, taskState } from "../shared/words";
import { ChooseTemplate } from "./ChooseTemplate";
import { TemplateExample } from "./TemplateExample";
import { TemplateForm } from "./TemplateForm";
import { type Template, templateOf, valuesOf } from "./templates";

function Cards({ bot }: { bot: Bot }) {
  return (
    <>
      <TemplateCard bot={bot} />
      <Background bot={bot} />
      <Quick bot={bot} />
    </>
  );
}

/** The status line of what `bot` runs: the template's own words, and when it acts next. */
function templateLine(bot: Bot, clock: number): string {
  const { turns } = bot;
  if (turns === null || notOnline(bot) !== null || turns.turn !== null) {
    return doingLine(bot);
  }
  const template = templateOf(setupOf(bot, "b").template);
  const acts = turns.plan.tasks.find((task) => task.key === template.id);
  const due = turns.due[template.id];
  if (acts === undefined || due === undefined) {
    return template.status;
  }
  // Nothing to do, or tried again: then the app's own words, since the author's don't fit.
  return turns.nothing[acts.key] !== undefined || turns.problem[acts.key] !== undefined
    ? capital(taskState(bot, acts.key, clock).text)
    : template.status.replace("{next}", countdown(due - clock));
}

function counted(bot: Bot, template: Template, clock: number): { label: string; value: string }[] {
  return template.counters.flatMap(({ label, key, of }) => {
    if (of !== "next") {
      const value = tallyOf(bot, key)[of];
      return [{ label, value: of === "money" ? money(value) : count(value) }];
    }
    const when = bot.turns?.plan.tasks.find((task) => task.key === key)?.when;
    const due = bot.turns?.due[key];
    if (when === undefined || when.at === "asked" || due === undefined) {
      return [];
    }
    return [
      { label, value: when.at === "level" ? `at ${amount(when.value)}` : countdown(due - clock) },
    ];
  });
}

/** Whether anything `setup` runs needs a preset. */
function needsPreset(setup: TemplateSetup): boolean {
  return [setup.template, ...setup.background.map((one) => one.template)].some(
    (id) => templateOf(id).needsPreset,
  );
}

const withValues = (setup: TemplateSetup, template: Template, values: Values): TemplateSetup => ({
  ...setup,
  values: { ...setup.values, [template.id]: values },
});

function TemplateCard({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const [setup, change] = useSetup(bot, "b");
  const preset = usePreset()(bot);
  const [open, setOpen] = useState<"choose" | "edit" | null>(null);
  const template = templateOf(setup.template);
  const locked = template.needsPreset && preset !== "on";
  const online = isHere(bot);
  const save = (next: Template, values: Values) => {
    change(
      { ...withValues(setup, next, values), template: next.id },
      {
        phrase:
          next.id === setup.template
            ? `changed the settings of ${bot.name}'s “${next.name}”`
            : `changed ${bot.name}'s template to “${next.name}”`,
      },
    );
    if (!online) {
      note(`Saved. ${bot.name} begins when you start it.`);
    }
    setOpen(null);
  };
  return (
    <Panel
      name="template-card"
      title={`Template: ${template.name}`}
      aside={
        <Button
          data-name="change-template"
          variant="outline"
          size="sm"
          onClick={() => setOpen("choose")}
        >
          Change template
        </Button>
      }
    >
      <div className="flex flex-col gap-3">
        <SetUpLikeNote bot={bot} />
        <Doing bot={bot} idle={templateLine(bot, world.clock)} />
        <Counters all={counted(bot, template, world.clock)} />
        <LastPayout bot={bot} task={`${template.id}:payout`} />
        <TaskProblem bot={bot} task={template.id} />
        <TaskProblem bot={bot} task={`${template.id}:payout`} />
        {openProblem(bot, world) === null ? <Problem bot={bot} /> : null}
        {locked ? <PresetOff bot={bot} why="to change its settings" /> : null}
        <div className="-mx-1 flex flex-wrap gap-1 rule-t pt-2">
          {locked ? null : (
            <Button
              data-name="settings-button"
              variant="ghost"
              size="sm"
              onClick={() => setOpen("edit")}
            >
              Settings
            </Button>
          )}
          <SetUpLike
            bot={bot}
            summary={(other) => {
              const theirs = setupOf(other, "b");
              return [
                templateOf(theirs.template).about,
                ...theirs.background.map(
                  (one) => `In the background: ${templateOf(one.template).name}.`,
                ),
              ].join(" ");
            }}
            needsPreset={(other) => needsPreset(setupOf(other, "b"))}
            onTake={(other) => {
              const theirs = setupOf(other, "b");
              // A position is a setting like the others here: only the app knows it's a place.
              const values = Object.fromEntries(
                Object.entries(theirs.values).map(([id, all]) => [
                  id,
                  "position" in all
                    ? { ...all, position: setup.values[id]?.position ?? null }
                    : all,
                ]),
              );
              change(
                { ...theirs, values: { ...setup.values, ...values } },
                { phrase: `set ${bot.name} up like ${other.name}`, from: other.name },
              );
            }}
          />
        </div>
      </div>
      {open === "choose" ? (
        <ChooseTemplate
          bot={bot}
          kind="main"
          setup={setup}
          submit={online ? "Start" : "Save"}
          onChoose={save}
          onClose={() => setOpen(null)}
        />
      ) : null}
      {open === "edit" ? (
        <TemplateForm
          bot={bot}
          template={template}
          values={valuesOf(setup, template)}
          submit="Save"
          onSubmit={(values) => save(template, values)}
          onClose={() => setOpen(null)}
        />
      ) : null}
    </Panel>
  );
}

/** What stands under a card where the preset is off or the server has none. */
function Without({ bot, why, what }: { bot: Bot; why: string; what: string }) {
  const preset = usePreset()(bot);
  return preset === "off" ? (
    <PresetOff bot={bot} why={why} />
  ) : preset === "none" ? (
    <NoPreset bot={bot} what={what} />
  ) : null;
}

function Background({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const [setup, change] = useSetup(bot, "b");
  const preset = usePreset()(bot);
  const [adding, setAdding] = useState(false);
  const [editing, setEditing] = useState<string | null>(null);
  const edited = editing === null ? null : templateOf(editing);
  return (
    <Panel
      name="background-templates"
      title="In the background"
      aside={
        <Button
          data-name="add-template"
          variant="outline"
          size="sm"
          onClick={() => setAdding(true)}
        >
          <PlusIcon aria-hidden />
          Add
        </Button>
      }
    >
      {setup.background.length === 0 ? (
        <p className="text-muted-foreground">
          Nothing yet. A template here runs beside the bot's own.
        </p>
      ) : (
        <Moves as="ul" className="-my-1 rule-y">
          {setup.background.map(({ template: id, on }) => {
            const template = templateOf(id);
            const state = taskState(bot, id, world.clock);
            const locked = template.needsPreset && preset !== "on";
            const today = counted(bot, template, world.clock)
              .map((one) => `${one.label}: ${one.value}`)
              .join(", ");
            return (
              <li
                data-name="background-template"
                key={id}
                data-key={id}
                className="flex flex-col gap-2 py-2.5"
              >
                <div className="flex items-start gap-3">
                  <Switch
                    label={template.name}
                    on={on}
                    onChange={(next) =>
                      change({
                        ...setup,
                        background: setup.background.map((one) =>
                          one.template === id ? { ...one, on: next } : one,
                        ),
                      })
                    }
                  />
                  <div className="flex min-w-0 flex-1 flex-col">
                    <span className="leading-7 font-semibold">{template.name}</span>
                    <span
                      className={cx(
                        "text-note",
                        state.phase === "running"
                          ? "font-semibold tone-info tone-word"
                          : "text-muted-foreground",
                      )}
                    >
                      {on ? state.text : "paused"}
                    </span>
                    <span className="text-note text-muted-foreground">{today}</span>
                    <LastPayout bot={bot} task={id} />
                  </div>
                  {locked ? null : (
                    <Button
                      variant="ghost"
                      size="sm"
                      data-name="settings-button"
                      aria-label={`Settings of ${template.name}`}
                      onClick={() => setEditing(id)}
                    >
                      Settings
                    </Button>
                  )}
                </div>
                <TaskProblem bot={bot} task={id} />
              </li>
            );
          })}
        </Moves>
      )}
      {preset === "on" ? null : (
        <div className="mt-2 rule-t pt-2.5">
          <Without
            bot={bot}
            why="to pay out and to buy spawners"
            what="Paying out and buying spawners"
          />
        </div>
      )}
      {adding ? (
        <ChooseTemplate
          bot={bot}
          kind="background"
          setup={setup}
          submit="Add"
          onChoose={(template, values) => {
            change(
              {
                ...withValues(setup, template, values),
                background: [...setup.background, { template: template.id, on: true }],
              },
              { phrase: `added “${template.name}” to ${bot.name}` },
            );
            setAdding(false);
          }}
          onClose={() => setAdding(false)}
        />
      ) : null}
      {edited === null ? null : (
        <TemplateForm
          bot={bot}
          template={edited}
          values={valuesOf(setup, edited)}
          submit="Save"
          onSubmit={(values) => {
            change(withValues(setup, edited, values));
            setEditing(null);
          }}
          onRemove={() => {
            change(
              {
                ...setup,
                background: setup.background.filter((one) => one.template !== edited.id),
              },
              { phrase: `removed “${edited.name}” from ${bot.name}` },
            );
            setEditing(null);
          }}
          onClose={() => setEditing(null)}
        />
      )}
    </Panel>
  );
}

function Quick({ bot }: { bot: Bot }) {
  const tip = useTip();
  const [setup, change] = useSetup(bot, "b");
  const preset = usePreset()(bot);
  const [adding, setAdding] = useState(false);
  const [editing, setEditing] = useState<string | null>(null);
  const edited = editing === null ? null : templateOf(editing);
  const { turns } = bot;
  const waits = turns?.waiting.find((one) => one.clicked);
  const waiting = turns?.plan.tasks.find((task) => task.key === waits?.key);
  if (preset !== "on") {
    return (
      <Panel name="quick-actions" title="Quick actions">
        <Without bot={bot} why="to sell and pay out" what="They" />
      </Panel>
    );
  }
  return (
    <Panel
      name="quick-actions"
      title="Quick actions"
      aside={
        <Button
          data-name="add-template"
          variant="outline"
          size="sm"
          onClick={() => setAdding(true)}
        >
          <PlusIcon aria-hidden />
          Add
        </Button>
      }
    >
      {setup.quick.length === 0 ? (
        <p className="text-muted-foreground">None yet. Add what you want to do with one click.</p>
      ) : (
        <Moves as="ul" className="flex flex-wrap gap-2">
          {setup.quick.map((id) => {
            const template = templateOf(id);
            return (
              <li key={id} data-key={id} className="inline-flex gap-0.5">
                <NowButton
                  bot={bot}
                  task={id}
                  label={template.name}
                  name={`${template.name}, ${bot.name}`}
                />
                <Button
                  variant="ghost"
                  size="icon-sm"
                  data-name="settings-button"
                  aria-label={`Settings of ${template.name}`}
                  onClick={() => setEditing(id)}
                  {...tip("Settings", "top")}
                >
                  <SlidersHorizontalIcon aria-hidden />
                </Button>
              </li>
            );
          })}
        </Moves>
      )}
      {waiting === undefined || turns?.turn == null ? null : (
        <p className="mt-2 text-note text-muted-foreground">
          {TASKS[waiting.kind].now}: waiting, the bot is {lower(TASKS[turns.turn.kind].doing)}.
        </p>
      )}
      <div className="mt-2 empty:hidden">
        <TaskProblem bot={bot} task="pay-out-now" />
      </div>
      {adding ? (
        <ChooseTemplate
          bot={bot}
          kind="quick"
          setup={setup}
          submit="Add"
          onChoose={(template, values) => {
            change({
              ...withValues(setup, template, values),
              quick: [...setup.quick, template.id],
            });
            setAdding(false);
          }}
          onClose={() => setAdding(false)}
        />
      ) : null}
      {edited === null ? null : (
        <TemplateForm
          bot={bot}
          template={edited}
          values={valuesOf(setup, edited)}
          submit="Save"
          onSubmit={(values) => {
            change(withValues(setup, edited, values));
            setEditing(null);
          }}
          onRemove={() => {
            change({ ...setup, quick: setup.quick.filter((one) => one !== edited.id) });
            setEditing(null);
          }}
          onClose={() => setEditing(null)}
        />
      )}
    </Panel>
  );
}

export const TEMPLATES_ACTIVITY: Activity = {
  name: (bot) => templateOf(setupOf(bot, "b").template).name,
  line: templateLine,
  Cards,
  CardActions,
  workshop: {
    intro: "Scripts and custom jobs. One that declares its settings can be chosen as a template.",
    row: "How a script becomes a template",
    about:
      "A script says its name, one line about itself, and its settings. The app draws the form from them.",
    Example: TemplateExample,
  },
};
