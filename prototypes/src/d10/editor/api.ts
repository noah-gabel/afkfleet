// The script API as the editor reads it: the app's own description (packages/ui/src/generated/script-api.ts),
// and what D10 adds to it: the job's settings, its status and its numbers, and what a background task says.
import type { ScriptApiMember } from "../../../../packages/ui/src/generated/ScriptApiMember";
import type { ScriptApiObject } from "../../../../packages/ui/src/generated/ScriptApiObject";
import { SCRIPT_API } from "../../../../packages/ui/src/generated/script-api";
import { isTask, type Made } from "../types";
import { kindWords } from "../words";

const method = (name: string, signature: string, summary: string): ScriptApiMember => ({
  name,
  kind: "method",
  signature,
  summary,
  level: 4,
});

const STATUS: ScriptApiObject = {
  name: "status",
  kind: "game",
  summary: "What the bot's page says while it runs.",
  members: [
    method("show", "show(key, values)", "Shows one of the job's sentences; values fills its gaps."),
  ],
  level: 4,
};
const COUNT: ScriptApiObject = {
  name: "count",
  kind: "game",
  summary: "The job's numbers of today, on the bot's page.",
  members: [method("add", "add(key, more)", "Adds to one of the job's numbers.")],
  level: 4,
};
const TASK: ScriptApiObject = {
  name: "task",
  kind: "game",
  summary: "The background task itself.",
  members: [
    method("done", "done()", "It's done: the job goes on."),
    method("fail", "fail(why)", "It can't do it: the job goes on, and the bot's page says why."),
  ],
  level: 4,
};
const hook = (name: string, signature: string, summary: string): ScriptApiMember => ({
  name,
  kind: "hook",
  signature,
  summary,
  level: 4,
});
const ON_PRESS = hook(
  "on_press",
  "fn on_press(key)",
  "Somebody pressed one of the job's quick actions.",
);
const ON_PAUSE = hook("on_pause", "fn on_pause()", "A background task takes over for a moment.");
const ON_RESUME = hook(
  "on_resume",
  "fn on_resume()",
  "The background task is done, and the job goes on.",
);
const ON_RUN = hook("on_run", "fn on_run()", "It's the task's turn. End it with task.done().");

const HOOKS = "hooks";
const SHIPPED = SCRIPT_API.objects.filter((one) => one.name !== HOOKS);
const OLD_HOOKS = SCRIPT_API.objects.find((one) => one.name === HOOKS)?.members ?? [];
const OBJECTS = new Map([...SHIPPED, STATUS, COUNT, TASK].map((one) => [one.name, one]));

/** What a script may name to reach the game; `settings` beside what the description has. */
export const GAME_OBJECTS: ReadonlySet<string> = new Set([
  ...SHIPPED.filter((one) => one.kind === "game").map((one) => one.name),
  "settings",
  "status",
  "count",
  "task",
]);

/** What's being edited: one thing at a time. */
let edited: Made | null = null;
export const describeTo = (made: Made): void => {
  edited = made;
};
export const editedNow = (): Made | null => edited;

const settings = (): ScriptApiObject => ({
  name: "settings",
  kind: "game",
  summary: "What the bot's person set.",
  members: (edited?.settings ?? []).map((one) => ({
    name: one.key,
    kind: "property",
    signature: one.key,
    summary: `${one.label}: ${kindWords(one)}.`,
    level: 4,
  })),
  level: 4,
});

export function objectNamed(name: string): ScriptApiObject | undefined {
  return name === "settings" ? settings() : OBJECTS.get(name);
}

export function memberOf(object: ScriptApiObject, name: string): ScriptApiMember | undefined {
  return object.members.find((member) => member.name === name);
}

/** The parts the app calls by itself. */
export const hooksNow = (): readonly ScriptApiMember[] =>
  edited !== null && isTask(edited)
    ? [ON_RUN, ...OLD_HOOKS.filter(({ name }) => name !== "on_join")]
    : [...OLD_HOOKS, ON_PRESS, ON_PAUSE, ON_RESUME];

/** All of it, for "Look it up". */
export const reference = (): readonly ScriptApiObject[] => [
  {
    name: "parts",
    kind: "hooks",
    summary: "What the app calls by itself. You write what happens in it.",
    members: [...hooksNow()],
    level: 1,
  },
  settings(),
  STATUS,
  COUNT,
  ...(edited !== null && isTask(edited) ? [TASK] : []),
  // The app says "job" where the script API's own description still says "mode".
  ...SHIPPED.map((one) => ({ ...one, summary: one.summary.replaceAll(/\bmode\b/g, "job") })),
];

export const EXAMPLES = SCRIPT_API.examples;

/** A name in a chain, and whether it's called: `menu.slot(13)` is `menu`, then `slot` called. */
export interface ChainPart {
  readonly name: string;
  readonly called: boolean;
}

/** Where a chain leads: `keys.forward` is an `input`, `menu.slot(13)` a `slot`. */
export function resolveCalls(parts: readonly ChainPart[]): ScriptApiObject | undefined {
  const [first, ...rest] = parts;
  if (first === undefined || first.called || !GAME_OBJECTS.has(first.name)) {
    return undefined;
  }
  let object = objectNamed(first.name);
  for (const part of rest) {
    const member = object === undefined ? undefined : memberOf(object, part.name);
    const next = part.called ? member?.answers : member?.object;
    object = next === undefined ? undefined : OBJECTS.get(next);
  }
  return object;
}

export function resolveChain(names: readonly string[]): ScriptApiObject | undefined {
  return resolveCalls(names.map((name) => ({ name, called: false })));
}
