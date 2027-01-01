// The Workshop's shelf: every job and background task an admin of this fleet made. The three people of the
// prototype share it, since it's one fleet: what alex shares, kim finds under "Change job". A change that isn't
// saved is a draft: the bots go on with what was saved.
import { useSyncExternalStore } from "react";
import type { JobDeclaration, TaskDeclaration } from "../d3/a/declared";
import type { JobSetup } from "../d3/own";
import type {
  Bot,
  Edition,
  MadeJobId,
  MadeTaskId,
  ShippedJobId,
  World,
} from "../shared/world/types";
import { asScript } from "./asScript";
import { emptyJob, emptyTask, FIRST, fromOurs } from "./ours";
import { type Played, play } from "./rhai/play";
import { isTask, type Made, type Shelved, type Values } from "./types";

/** Somebody tries what they made on one of their bots. */
export interface Trial {
  id: Made["id"];
  /** As it was when the try began. */
  made: Made;
  bot: string;
  edition: Edition;
  values: Values;
  /** On the world's clock. */
  startedAt: number;
  endedAt: number | null;
  presses: readonly { at: number; key: string }[];
}
interface Shelf {
  items: readonly Shelved[];
  trial: Trial | null;
  /** Quick actions of made jobs that were pressed, by bot, on the world's clock. */
  presses: Readonly<Record<string, readonly { at: number; key: string }[]>>;
  /** The server finds something in the next save that the app couldn't see. */
  refusesNext: boolean;
  /** A job that a bot has which the person may not change. */
  held: string | null;
}

const START: Shelf = { items: FIRST, trial: null, presses: {}, refusesNext: false, held: null };
let shelf = START;
const listeners = new Set<() => void>();
const put = (next: Shelf) => {
  shelf = next;
  for (const tell of listeners) {
    tell();
  }
};
export const resetShelf = (): void => put(START);
const subscribe = (tell: () => void) => {
  listeners.add(tell);
  return () => listeners.delete(tell);
};
/** The shelf; whoever asks is drawn anew when it changes. */
export const useShelf = (): Shelf => useSyncExternalStore(subscribe, () => shelf);

/** What's being written goes by this ID: the preview and a try show it, and no bot can have it. */
const DRAFT = "~draft";
export const draftId = <T extends Made["id"]>(id: T): T => `${id}${DRAFT}` as T;
const bare = (id: string): string => id.replace(DRAFT, "");

export const shelvedOf = (id: string): Shelved | null =>
  shelf.items.find(({ now }) => now.id === bare(id)) ?? null;

/** What `id` is: as saved, or as it's being written. */
export function madeOf(id: string): Made | null {
  const found = shelvedOf(id);
  return found === null ? null : id.endsWith(DRAFT) ? (found.draft ?? found.now) : found.now;
}

export const isMade = (id: string): id is MadeJobId | MadeTaskId => /^(?:job|task):/.test(id);

/** What a job somebody made declares, as ours do. */
export function madeJob(id: MadeJobId): JobDeclaration {
  const made = madeOf(id) ?? { ...emptyJob(id), name: "A job that's gone" };
  return {
    id,
    name: made.name === "" ? "New job" : made.name,
    line: made.line,
    picture: () => ({ item: made.picture, kinds: 1 }),
    settings: made.settings,
    tasks: made.tasks as JobDeclaration["tasks"],
    actions: [],
    needsPreset: false,
    made,
  };
}

export function madeTask(id: MadeTaskId): TaskDeclaration {
  const made = madeOf(id) ?? { ...emptyTask(id), name: "A task that's gone" };
  return {
    id,
    name: made.name === "" ? "New background task" : made.name,
    settings: made.settings,
    needsPreset: false,
    made,
  };
}

/** What `setup` holds for a made job or task, its defaults where nobody set anything. */
export function madeValues(setup: Pick<JobSetup, "made">, id: string): Values {
  return { ...madeOf(id)?.starts, ...setup.made[id] };
}

/** The made jobs `me` can pick for a bot: their own and the shared ones, never one that wasn't saved yet. */
export const pickable = (me: string, what: "job" | "task"): readonly Shelved[] =>
  shelf.items.filter(
    (one) => !one.isNew && (one.isShared || one.by === me) && isTask(one.now) === (what === "task"),
  );

/** The bots that have it, as their job or beside it. */
export const usersOf = (world: World, id: string): readonly Bot[] =>
  world.bots.filter((bot) => {
    const own = bot.turns?.own as JobSetup | undefined;
    return own !== undefined && (own.job === id || own.made[id]?.on === true);
  });

/** A Member's own list of steps, from before only Admins and the Owner made jobs. It stays with the Member's bots as
 *  it is, and an admin makes a job of it with a copy. */
export const isOld = ({ people }: World, { by }: Shelved): boolean =>
  people.find(({ name }) => name === by)?.role === "Member";

/** What stands in the Workshop for whoever looks: what's shared, their own, and what Members made before. */
export const maySee = (world: World, one: Shelved): boolean =>
  one.isShared || one.by === world.me || world.setup?.role === "Owner" || isOld(world, one);

/** Who changes a job: whoever made it, and the Owner, who changes them all. Everybody else copies it. */
export const mayChange = (world: World, one: Shelved): boolean =>
  one.isNew || one.by === world.me || (world.setup?.role === "Owner" && !isOld(world, one));

// What its author does.

const edit = (id: string, change: (one: Shelved) => Shelved) =>
  put({
    ...shelf,
    items: shelf.items.map((one) => (one.now.id === bare(id) ? change(one) : one)),
  });

/** A change of the draft; what's as it was saved is no draft. */
export const setDraft = (id: string, change: (made: Made) => Made): void =>
  edit(id, (one) => {
    const draft = change(one.draft ?? one.now);
    return {
      ...one,
      draft: !one.isNew && JSON.stringify(draft) === JSON.stringify(one.now) ? null : draft,
    };
  });
export const dropDraft = (id: string): void =>
  edit(id, (one) => ({ ...one, draft: null, clash: null }));

export type From = { is: "empty" } | { is: "ours"; job: ShippedJobId } | { is: "copy"; id: string };
let born = 0;
/** Puts a new one on the shelf, which nobody else sees, and says what it's called there. */
export function begin(what: "job" | "task", from: From, by: string): Made["id"] {
  born += 1;
  const id: Made["id"] = `${what}:new-${born}`;
  const copied = from.is === "copy" ? madeOf(from.id) : null;
  const made: Made =
    from.is === "ours"
      ? { ...fromOurs(from.job, id), name: freeName(fromOurs(from.job, id).name) }
      : copied !== null
        ? { ...copied, id, name: freeName(copied.name) }
        : what === "job"
          ? emptyJob(id)
          : emptyTask(id);
  put({
    ...shelf,
    items: [
      ...shelf.items,
      {
        now: made,
        before: null,
        draft: made,
        by,
        isShared: false,
        isNew: true,
        saved: "",
        tried: null,
        ranOn: { java: false, bedrock: false },
        clash: null,
      },
    ],
  });
  return id;
}
/** `name`, or `name 2` where there's one already. */
function freeName(name: string): string {
  const taken = (one: string) =>
    shelf.items.some(({ now }) => now.name === one) || one === name.replace(/ \d+$/, "");
  const plain = name.replace(/ \d+$/, "");
  for (let n = 2; ; n += 1) {
    if (!taken(`${plain} ${n}`)) {
      return `${plain} ${n}`;
    }
  }
}

/** Saves the draft; every bot that has it goes on with it at once. */
export const save = (id: string, isShared?: boolean): void =>
  edit(id, (one) => ({
    ...one,
    before: one.isNew ? null : one.now,
    now: one.draft ?? one.now,
    draft: null,
    isNew: false,
    isShared: isShared ?? one.isShared,
    saved: "just now",
    clash: null,
  }));
export const share = (id: string, isShared: boolean): void =>
  edit(id, (one) => ({ ...one, isShared }));
/** The last version again, as a draft: it's saved like every other change. */
export const goBack = (id: string): void =>
  edit(id, (one) => (one.before === null ? one : { ...one, draft: one.before }));
export const remove = (id: string): void =>
  put({
    ...shelf,
    items: shelf.items
      .filter(({ now }) => now.id !== id)
      // A background task that's gone is beside no job any more.
      .map((one) => ({
        ...one,
        now: without(one.now, id),
        draft: one.draft && without(one.draft, id),
      })),
    trial: shelf.trial?.id === id ? null : shelf.trial,
  });
const without = (made: Made, id: string): Made => ({
  ...made,
  tasks: made.tasks.filter((one) => one !== id),
  actions: made.actions.filter(({ runs }) => runs.do !== "task" || runs.id !== id),
});

// What others do to it, for the bar's "Make it happen".

/** The saved one somebody is changing. */
export const changing = (): Shelved | null =>
  shelf.items.find(({ draft, isNew }) => draft !== null && !isNew) ?? null;
/** Another admin saves it meanwhile, with another sentence. */
export const savedByAnother = (id: string, by: string): void =>
  edit(id, (one) => ({
    ...one,
    before: one.now,
    now: { ...one.now, line: `${one.now.line.replace(/\.$/, "")}, as ${by} wants it.` },
    clash: { by },
  }));
/** A bot the person has no right to change gets the job `id`; `null`: none has. */
export const hold = (id: string | null): void => put({ ...shelf, held: id });
export const refuseNext = (is: boolean): void => put({ ...shelf, refusesNext: is });

// Trying it.

const PLAYS_S = 3_600;
export const startTrial = (trial: Omit<Trial, "endedAt" | "presses">): void =>
  put({ ...shelf, trial: { ...trial, endedAt: null, presses: [] } });
export function endTrial(clock: number): void {
  const { trial } = shelf;
  if (trial === null || trial.endedAt !== null) {
    return;
  }
  const { broke } = trialPlay(trial);
  const isBroken = broke !== null && broke.at <= clock - trial.startedAt;
  put({ ...shelf, trial: { ...trial, endedAt: clock } });
  edit(trial.id, (one) => ({
    ...one,
    tried: { bot: trial.bot, isGood: !isBroken, of: JSON.stringify(trial.made) },
    ranOn: isBroken ? one.ranOn : { ...one.ranOn, [trial.edition]: true },
  }));
}
/** A Bedrock bot of this fleet does it: from then on it's known to work there (D8-10). */
export function ranOnBedrock(id: string): void {
  if (shelvedOf(id)?.ranOn.bedrock === false) {
    edit(id, (one) => ({ ...one, ranOn: { ...one.ranOn, bedrock: true } }));
  }
}
export const forgetTrial = (): void => put({ ...shelf, trial: null });
export const pressTrial = (key: string, clock: number): void => {
  const { trial } = shelf;
  if (trial !== null) {
    put({
      ...shelf,
      trial: { ...trial, presses: [...trial.presses, { at: clock - trial.startedAt, key }] },
    });
  }
};
export const trialPlay = ({ made, values, presses }: Trial): Played =>
  played(made, values, PLAYS_S, presses);

/** A press of a made job's quick action on a bot's page. */
export const press = (bot: string, key: string, clock: number): void =>
  put({
    ...shelf,
    presses: { ...shelf.presses, [bot]: [...(shelf.presses[bot] ?? []), { at: clock, key }] },
  });
export const pressesOn = (bot: string) => shelf.presses[bot] ?? [];

// What it does, played once and kept: a bot's page asks again with every second.

const KEEPS = 24;
const plays = new Map<string, Played>();
export function played(
  made: Made,
  values: Values,
  seconds: number,
  presses: readonly { at: number; key: string }[] = [],
): Played {
  const key = JSON.stringify([made, values, seconds, presses]);
  const known = plays.get(key);
  if (known !== undefined) {
    return known;
  }
  const fresh = play(made.does === "steps" ? asScript(made) : made, values, { seconds, presses });
  if (plays.size >= KEEPS) {
    plays.delete(plays.keys().next().value ?? "");
  }
  plays.set(key, fresh);
  return fresh;
}
