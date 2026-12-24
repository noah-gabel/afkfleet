// D9: how the fake fleet's knowledge of its servers changes: a server renames something, a new version of
// a preset comes, an admin changes a value, a bot starts and takes what's new. Each of them leaves its
// line in the timeline and in the audit log.
import { timeOfDay } from "../format";
import { type Event, faultId, happened, withBot } from "./change";
import { serverOf } from "./jobs";
import {
  DETAIL_KEYS,
  type DetailKey,
  type Details,
  hasDetails,
  inWords,
  type Misfit,
  MORE_TEXTS,
  misfitOf,
  misfitWords,
  NO_DETAILS,
  type Notice,
  type Preset,
  type PresetWorld,
  type Run,
  type ServerCopy,
  shownValue,
} from "./presets";
import { jobDoing, rests, sellsByItself } from "./turns";
import type { Bot, ServerId, World } from "./types";

/**
 * What the bar can make happen to a server: D9's three changes over time, and in C that somebody else puts
 * the details right.
 */
export type MadeToServer = "rename" | "fixed" | "version" | "appears";

const same = (one: Details, other: Details) => DETAIL_KEYS.every((key) => one[key] === other[key]);

const withPresets = (world: World, change: Partial<PresetWorld>): World =>
  world.presets === null ? world : { ...world, presets: { ...world.presets, ...change } };

const withServer = (world: World, server: ServerId, copy: ServerCopy): World =>
  world.presets === null
    ? world
    : withPresets(world, { servers: { ...world.presets.servers, [server]: copy } });

/** What `bot` goes by on its server, and how the server really is; null outside D9. */
export function serverFor({ presets }: World, bot: Bot): { known: Details; real: Details } | null {
  return presets === null
    ? null
    : {
        // One that's off takes the newest when it starts.
        known: ((isOn(bot) ? presets.runs[bot.name] : undefined) ?? presets.servers[bot.server])
          .details,
        real: presets.real[bot.server],
      };
}

const isOn = ({ state }: Bot) =>
  state === "online" || state === "reconnecting" || state === "waiting";

/** The newest there is for the bots on a server. */
const newest = ({ preset, details }: ServerCopy): Run => ({
  version: preset?.version ?? null,
  details,
});

/** Whether `bot` still runs with something older than what the fleet has for its server. */
export function isBehind({ presets }: World, bot: Bot): boolean {
  const run = presets?.runs[bot.name];
  if (presets === null || run === undefined || bot.state !== "online") {
    return false;
  }
  const now = newest(presets.servers[bot.server]);
  return run.version !== now.version || !same(run.details, now.details);
}

const withRun = (world: World, name: string, run: Run): World =>
  world.presets === null
    ? world
    : withPresets(world, { runs: { ...world.presets.runs, [name]: run } });

/** The bot `name` has just come online: it takes the newest details of its server with it. */
export function joined(world: World, name: string): World {
  const bot = world.bots.find((one) => one.name === name);
  if (world.presets === null || bot === undefined) {
    return world;
  }
  const copy = world.presets.servers[bot.server];
  const now = newest(copy);
  const before = world.presets.runs[name];
  const next = withRun(world, name, now);
  const isNews =
    before === undefined
      ? hasDetails(copy)
      : before.version !== now.version || !same(before.details, now.details);
  return isNews
    ? happened(next, {
        kind: "preset",
        phrase: runsWith(serverOf(bot.server).name, now, before),
        bot: name,
        byItself: true,
      })
    : next;
}

/** `runs with version 4 of the HugoSMP preset now, version 3 before`. */
function runsWith(server: string, now: Run, before: Run | undefined): string {
  if (now.version === null || now.version === before?.version) {
    return `runs with ${server}'s changed details now`;
  }
  const was = before?.version == null ? "" : `, version ${before.version} before`;
  return `runs with version ${now.version} of the ${server} preset now${was}`;
}

/** The bot `name` met something its preset doesn't know: its job stops, and it needs its person. */
export function stoppedBy(world: World, name: string, misfit: Misfit): World {
  const bot = world.bots.find((one) => one.name === name);
  if (bot === undefined || bot.turns === null) {
    return world;
  }
  const { plan } = bot.turns;
  const fault = { at: world.clock, id: faultId(world), misfit };
  const time = timeOfDay(world.clock);
  const { sees, knows, key } = misfit;
  const log = [
    `${time}  ${name} on ${serverOf(bot.server).name}: ${inWords(key)}`,
    `${time}  the preset says "${knows}", the bot saw ${sees === "" ? "nothing" : `"${sees}"`}`,
    `${time}  stopped, error ${fault.id}`,
  ];
  const why = misfitWords(key).replace("this preset", "its preset").replace(/\.$/, "");
  return happened(
    {
      ...withBot(world, name, (one) =>
        one.turns === null
          ? one
          : { ...one, turns: { ...one.turns, turn: null, waiting: [], fault } },
      ),
      faults: [
        { at: fault.at, id: fault.id, bot: name, job: jobDoing(plan), log },
        ...world.faults,
      ],
    },
    {
      kind: "bot",
      phrase: `stopped its job: ${why.charAt(0).toLowerCase()}${why.slice(1)}`,
      bot: name,
      byItself: true,
    },
  );
}

/** What `server`'s details say from now on, by an admin: its bots have it at once, and go on. */
export function saved(world: World, server: ServerId, details: Details): World {
  const { presets } = world;
  const copy = presets?.servers[server];
  if (presets === null || copy === undefined) {
    return world;
  }
  const keys = DETAIL_KEYS.filter((key) => details[key] !== copy.details[key]);
  const [only, ...others] = keys;
  if (only === undefined) {
    return world;
  }
  const { name } = serverOf(server);
  const isFirst = !hasDetails(copy);
  const asks = copy.asks.filter((key) => !keys.includes(key));
  let next = withServer(world, server, { ...copy, details, asks });
  if (isFirst) {
    // Whoever gave the server its details wants to see what comes of it.
    next = withPresets(next, { on: { ...presets.on, [server]: true } });
  }
  next = happened(next, {
    kind: "preset",
    phrase: isFirst
      ? `gave ${name} details of the fleet's own`
      : others.length === 0
        ? `changed ${name}'s details: ${inWords(only)} from “${shownValue(only, copy.details[only])}” to “${shownValue(only, details[only])}”`
        : `changed ${name}'s details: ${keys.map(inWords).join(", ")}`,
    bot: null,
  });
  for (const bot of next.bots.filter((one) => one.server === server && one.state === "online")) {
    next = given(next, bot);
  }
  return next;
}

/** `bot` has the newest details at once, and a job that didn't fit begins again. */
function given(world: World, bot: Bot): World {
  const { presets } = world;
  if (presets === null) {
    return world;
  }
  const waited = bot.turns?.fault?.misfit !== undefined;
  const next = withBot(
    withRun(world, bot.name, newest(presets.servers[bot.server])),
    bot.name,
    (one) =>
      one.turns === null || !waited
        ? one
        : { ...one, turns: { ...one.turns, fault: null, sellsSince: world.clock } },
  );
  return happened(next, {
    kind: "preset",
    phrase: `runs with ${serverOf(bot.server).name}'s changed details now${waited ? ", and goes on with its job" : ""}`,
    bot: bot.name,
    byItself: true,
  });
}

/** What the admin says to a value they had changed and the newest preset says anew. */
export function decided(world: World, server: ServerId, key: DetailKey, takes: boolean): World {
  const copy = world.presets?.servers[server];
  if (copy === undefined || copy.preset === null || !copy.asks.includes(key)) {
    return world;
  }
  const { preset } = copy;
  const next = withServer(world, server, {
    ...copy,
    asks: copy.asks.filter((one) => one !== key),
    details: takes ? { ...copy.details, [key]: preset.details[key] } : copy.details,
    came: takes ? [...copy.came, key] : copy.came,
  });
  const { name } = serverOf(server);
  return happened(next, {
    kind: "preset",
    phrase: takes
      ? `took ${inWords(key)} from version ${preset.version} of the ${name} preset`
      : `kept the fleet's own value for ${inWords(key)} on ${name}`,
    bot: null,
  });
}

/** An admin has read a notice. */
export const readNotice = (world: World, id: number): World =>
  world.presets === null
    ? world
    : withPresets(world, { notices: world.presets.notices.filter((one) => one.id !== id) });

/** An admin opened a server's sell menu with one of the bots, to see whether the details fit. */
export const triedWith = (world: World, server: ServerId, bot: string): World =>
  happened(world, {
    kind: "preset",
    phrase: `opened ${serverOf(server).name}'s sell menu with ${bot}, to try the details`,
    bot,
  });

export function madeToServer(world: World, what: MadeToServer): World {
  switch (what) {
    case "rename":
      return renamed(world);
    case "fixed":
      return fixedByAnother(world);
    case "version":
      return newVersion(world);
    case "appears":
      return arrived(world, "example", {
        version: 1,
        details: world.presets?.real.example ?? NO_DETAILS,
      });
  }
}

/** Why `what` can't happen now; null if it can. */
export function cannotMakeToServer({ presets }: World, what: MadeToServer): string | null {
  if (presets === null) {
    return "Only in topic D9";
  }
  if (what === "appears") {
    return presets.servers.example.preset === null ? null : "It has one";
  }
  if (what === "fixed") {
    return presets.option !== "c"
      ? "Only in option C: here everybody waits"
      : isOutdated(presets, "hugo")
        ? null
        : "There's nothing to put right";
  }
  const { preset } = presets.servers.hugo;
  if (what === "rename" || preset === null) {
    return null;
  }
  return preset.details.title === presets.real.hugo.title && moreText(preset.details) === null
    ? "It has nothing new to bring. Rename the menu first"
    : null;
}

/** HugoSMP renames its sell menu. Every bot that sells there tries it, and stops. */
function renamed(world: World): World {
  const { presets } = world;
  if (presets === null) {
    return world;
  }
  const { hugo } = presets.real;
  const last = Number(/ (\d+)$/.exec(hugo.title)?.[1] ?? 1);
  const title = `${hugo.title.replace(/ \d+$/, "")} ${last + 1}`;
  let next = withPresets(world, { real: { ...presets.real, hugo: { ...hugo, title } } });
  for (const bot of next.bots) {
    const server = serverFor(next, bot);
    const { turns } = bot;
    if (
      bot.server !== "hugo" ||
      bot.state !== "online" ||
      turns === null ||
      server === null ||
      sellsByItself(turns.plan) === null ||
      rests(turns)
    ) {
      continue;
    }
    const misfit = misfitOf("sell", server.known, server.real);
    next = misfit === null ? next : stoppedBy(next, bot.name, misfit);
  }
  return next;
}

/** A text of someone else's login that `details` don't have yet. */
const moreText = (details: Details): string | null =>
  MORE_TEXTS.find((text) => !details.elsewhere.split("\n").includes(text)) ?? null;

/** afkfleet is updated, and brings what HugoSMP is like by now. */
function newVersion(world: World): World {
  const old = world.presets?.servers.hugo.preset;
  if (world.presets === null || old == null) {
    return world;
  }
  const text = moreText(old.details);
  const elsewhere = text === null ? old.details.elsewhere : `${old.details.elsewhere}\n${text}`;
  return arrived(world, "hugo", {
    version: old.version + 1,
    details: { ...old.details, title: world.presets.real.hugo.title, elsewhere },
  });
}

/**
 * `preset` ships for `server` from now on. What the fleet hasn't changed comes by itself. What an admin
 * changed stays, and where the preset says something new about it, they're asked.
 */
function arrived(world: World, server: ServerId, preset: Preset): World {
  const { presets } = world;
  if (presets === null) {
    return world;
  }
  const copy = presets.servers[server];
  const before = copy.preset?.details ?? NO_DETAILS;
  const details = { ...copy.details };
  const came: DetailKey[] = [];
  const asks: DetailKey[] = [];
  for (const key of DETAIL_KEYS) {
    if (copy.details[key] === preset.details[key]) {
      continue;
    }
    if (copy.details[key] === before[key]) {
      details[key] = preset.details[key];
      came.push(key);
    } else if (preset.details[key] !== before[key] || copy.asks.includes(key)) {
      asks.push(key);
    }
  }
  const notice: Notice = {
    id: world.nextId,
    server,
    what: copy.preset === null ? "appeared" : "version",
    version: preset.version,
    at: world.clock,
  };
  const { name } = serverOf(server);
  let next = withPresets(withServer(world, server, { preset, details, came, asks }), {
    notices: [notice, ...presets.notices.filter((one) => one.server !== server)],
  });
  next = happened(next, {
    kind: "preset",
    phrase: `was updated and brought version ${preset.version} of the ${name} preset`,
    bot: null,
    subject: "afkfleet",
  } satisfies Event);
  // A bot that had no details at all has nothing to lose: it takes them at once.
  for (const bot of next.bots) {
    const run = presets.runs[bot.name];
    const hadNone = run !== undefined && same(run.details, NO_DETAILS);
    if (bot.server === server && bot.state === "online" && hadNone) {
      next = joined(next, bot.name);
    }
  }
  return next;
}

/** Another admin of the fleet than the signed-in user. */
const OTHER_ADMIN = "sam";

/** Whether `server`'s sell menu is another one than the fleet's details say. */
const isOutdated = ({ real, servers }: PresetWorld, server: ServerId) =>
  misfitOf("sell", servers[server].details, real[server]) !== null;

/** Another admin puts right what the fleet says of HugoSMP: a normal user only sees it end. */
function fixedByAnother(world: World): World {
  const { presets } = world;
  if (presets === null) {
    return world;
  }
  const { sell, title, button, reply } = presets.real.hugo;
  const details = { ...presets.servers.hugo.details, sell, title, button, reply };
  return { ...saved({ ...world, me: OTHER_ADMIN }, "hugo", details), me: world.me };
}
