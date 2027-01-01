// Before a change of a job is saved (D10): which bots have it, what becomes of what was set for them, and what's new
// in what it may send. Nothing of it is asked where nothing of it is so.
import { type ReactNode, useState } from "react";
import type { Control } from "../d3/a/declared";
import type { JobSetup } from "../d3/own";
import { plural, together } from "../shared/format";
import { BotTile } from "../shared/icons";
import { Sheet } from "../shared/Sheet";
import { Button, ChoiceCard } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { refuseNext, save, usersOf, useShelf } from "./shelf";
import { isTask, type Made, type Shelved } from "./types";
import { valueWords } from "./words";

/** What was set for `bot`, where somebody set anything. */
const setFor = (bot: Bot, id: string, key: string): unknown =>
  (bot.turns?.own as JobSetup | undefined)?.made[id]?.[key];

interface Change {
  title: string;
  words: string;
}

/** What `control` leaves of `value`; the value itself where it still fits. */
function within(control: Control, value: unknown): unknown {
  if (control.kind === "number") {
    return Math.min(control.max, Math.max(control.min, Number(value)));
  }
  return control.kind === "choice" && !control.options.some((one) => one.value === value)
    ? (control.options[0]?.value ?? null)
    : value;
}

/** What the change does to the settings of the bots that have it. */
function changesOf(before: Made, after: Made, users: readonly Bot[]): readonly Change[] {
  const found: Change[] = [];
  for (const control of before.settings) {
    if (after.settings.some(({ key }) => key === control.key)) {
      continue;
    }
    const had = users
      .map((bot) => ({ bot: bot.name, value: setFor(bot, before.id, control.key) }))
      .filter(({ value }) => value !== undefined);
    found.push({
      title: `“${control.label}” is gone`,
      words:
        had.length === 0
          ? "Nobody had set it to anything else."
          : `${had.map(({ bot, value }) => `${bot} had ${valueWords(control, value)}`).join(", ")}. It counts no more, and is back if you go back to the last version.`,
    });
  }
  for (const control of after.settings) {
    const was = before.settings.find(({ key }) => key === control.key);
    const start = after.starts[control.key] ?? null;
    if (was === undefined || was.kind !== control.kind) {
      const isEmpty =
        (control.kind === "item" &&
          control.needed &&
          (Array.isArray(start) ? start.length === 0 : start === null)) ||
        (control.kind === "price" && Object.keys((start ?? {}) as object).length === 0);
      found.push({
        title: `“${control.label}” is new`,
        words: isEmpty
          ? `${users.length === 1 ? "The bot waits" : "The bots wait"} until somebody fills it in.`
          : control.kind === "spot"
            ? "Each bot begins where it is now."
            : `Each bot begins with ${valueWords(control, start)}.`,
      });
      continue;
    }
    for (const bot of users) {
      const value = setFor(bot, before.id, control.key);
      const fits = value === undefined ? value : within(control, value);
      if (fits !== value) {
        found.push({
          title: `“${control.label}” doesn't fit for ${bot.name}`,
          words: `It has ${valueWords(was, value)}, and gets ${valueWords(control, fits)}.`,
        });
      }
    }
  }
  return found;
}

/** What it may send from now on that it couldn't before. */
const newMessages = (before: Made | null, after: Made): readonly string[] =>
  after.messages
    .map(({ text }) => text)
    .filter((text) => before?.messages.every((one) => one.text !== text) ?? true);

/** The line of its first loop, or of its first part. */
function loopOf({ script }: Made): number {
  const lines = script.split("\n");
  const at = lines.findIndex((line) => /^\s*(?:for|while|loop)\b/.test(line));
  return (at >= 0 ? at : lines.findIndex((line) => line.startsWith("fn "))) + 1;
}

export function SaveSheet({
  one,
  onClose,
  onTry,
  onCopy,
  onShow,
  onSaved,
}: {
  one: Shelved;
  onClose: () => void;
  onTry: () => void;
  /** Keeps the change as a job of its own. */
  onCopy: () => void;
  /** Goes to a line of the script. */
  onShow: (line: number) => void;
  onSaved: () => void;
}) {
  const { world } = useWorld();
  const { refusesNext, held } = useShelf();
  const isHeld = held === one.now.id;
  const isMine = one.by === world.me;
  const [refused, setRefused] = useState<number | null>(null);
  const after = one.draft ?? one.now;
  const before = one.isNew ? null : one.now;
  const users = usersOf(world, one.now.id);
  const others = users.filter(({ sharedBy }) => (sharedBy ?? world.me) !== one.by);
  const changes = before === null ? [] : changesOf(before, after, users);
  const sends = newMessages(before, after);
  const isTried = one.tried?.of === JSON.stringify(after) && one.tried.isGood;
  const [shared, setShared] = useState(one.isShared);
  const what = isTask(after) ? "background task" : "job";
  const title = `Save “${after.name}”`;
  if (isHeld) {
    return (
      <Sheet
        name="save-sheet"
        title={title}
        onClose={onClose}
        footer={
          <>
            <Button variant="outline" onClick={onClose}>
              Not yet
            </Button>
            <Button data-name="save-copy" className="flex-1" onClick={onCopy}>
              Save it as a copy
            </Button>
          </>
        }
      >
        <p data-name="save-held">
          A bot that you may not change has this {what} too, so you can't change what it does. Save
          yours as a copy, or ask the fleet's Owner.
        </p>
      </Sheet>
    );
  }
  return (
    <Sheet
      name="save-sheet"
      title={title}
      onClose={onClose}
      footer={
        <>
          <Button variant="outline" onClick={onClose}>
            Not yet
          </Button>
          <Button
            data-name="save-now"
            className="flex-1"
            disabled={refused !== null}
            onClick={() => {
              if (refusesNext && after.does === "script") {
                refuseNext(false);
                setRefused(loopOf(after));
                return;
              }
              save(one.now.id, shared);
              onSaved();
            }}
          >
            {shared && !one.isShared ? "Save, and share it" : "Save"}
          </Button>
        </>
      }
    >
      {refused === null ? null : (
        <div data-name="save-refused" role="alert" className="flex flex-col gap-2 surface-alert">
          <p>
            Not saved. Line {refused}: a part of the script could take too long here, so the server
            doesn't take it.
          </p>
          <Button
            size="sm"
            variant="outline"
            className="self-start"
            onClick={() => onShow(refused)}
          >
            Show it in the script
          </Button>
        </div>
      )}
      {isTried || refused !== null ? null : (
        <div data-name="not-tried" className="flex flex-col gap-2 surface-alert">
          <p>
            {one.tried?.of === JSON.stringify(after)
              ? "It stopped with a mistake when you tried it."
              : "You haven't tried it like this yet."}
          </p>
          <Button size="sm" variant="outline" className="self-start" onClick={onTry}>
            Try it first
          </Button>
        </div>
      )}
      {before === null ? null : (
        <Part
          title={
            users.length === 0
              ? "No bot has it"
              : `${plural(users.length, "bot has", "bots have")} it`
          }
        >
          {users.length === 0 ? null : (
            <>
              <ul className="rule-y surface-nest">
                {users.map((bot) => (
                  <li key={bot.name} className="flex items-center gap-2.5 px-3 py-2">
                    <BotTile name={bot.name} colour={bot.tile} />
                    <span className="min-w-0 flex-1 truncate font-mono font-semibold">
                      {bot.name}
                    </span>
                    <span className="text-note text-muted-foreground">
                      {bot.sharedBy === null ? "Yours" : `${bot.sharedBy}'s`}
                    </span>
                  </li>
                ))}
              </ul>
              <p className="text-note text-muted-foreground">
                {users.length === 1 ? "It goes" : "They go"} on with the change as soon as you save.
              </p>
            </>
          )}
        </Part>
      )}
      {changes.length === 0 || users.length === 0 ? null : (
        <Part title="What was set for them">
          <ul className="flex flex-col gap-2">
            {changes.map(({ title, words }) => (
              <li key={title} data-name="save-change" className="flex flex-col">
                <span className="font-semibold">{title}</span>
                <span className="text-muted-foreground">{words}</span>
              </li>
            ))}
          </ul>
        </Part>
      )}
      {sends.length === 0 ? null : (
        <Part title={before === null ? "It may type" : "It may now also type"}>
          <ul className="flex flex-col gap-1">
            {sends.map((text) => (
              <li key={text} className="font-mono text-xs">
                {text === "" ? "nothing yet" : text}
              </li>
            ))}
          </ul>
        </Part>
      )}
      <Part title={`Who can pick this ${what}?`}>
        <div className="flex flex-col gap-2">
          <ChoiceCard
            title={isMine ? "Only you" : `Only ${one.by}`}
            about={
              one.isShared && others.length > 0
                ? `Not possible: ${together(others.map(({ name }) => name))} ${others.length === 1 ? "has" : "have"} it.`
                : isMine
                  ? "For your own bots."
                  : `For ${one.by}'s own bots.`
            }
            chosen={!shared}
            onChoose={() => {
              if (others.length === 0) {
                setShared(false);
              }
            }}
          />
          <ChoiceCard
            title="Everybody in this fleet"
            about="They find it beside ours, and it looks the same."
            chosen={shared}
            onChoose={() => setShared(true)}
          />
        </div>
      </Part>
    </Sheet>
  );
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h3 className="type-section">{title}</h3>
      {children}
    </section>
  );
}
