// D9: what people do about what the fleet knows of its servers. An admin corrects a value for everyone, a
// person changes their own preset or puts one on a bot, somebody looks at a menu through a bot. Each of them
// leaves its line in the timeline or in the audit log. The bots take what's new at their next turn, without a
// restart. What a server or a release does by itself is in makeServer.ts.
import { capital } from "../format";
import { happened, withBot } from "./change";
import { serverOf } from "./jobs";
import {
  goesBy,
  ownerOf,
  serverFor,
  withOwn,
  withPick,
  withPresets,
  withRepliesSettled,
  withShipped,
} from "./known";
import { atSpawn } from "./post";
import {
  type DetailKey,
  type Details,
  detailOf,
  differs,
  FIRST_VERSION,
  inWords,
  LOOKS,
  type Look,
  type LookAt,
  misfitOf,
  type Opened,
  type OwnPreset,
  openedBy,
  type Picked,
  type PresetRef,
  type Shipped,
  shownValue,
  withCorrections,
} from "./presets";
import { askedNow, withExchange } from "./turns";
import type { Bot, ServerId, World } from "./types";

/** `sam's`, in the middle of a sentence. */
const whose = ({ me }: World, preset: OwnPreset): string =>
  preset.owner === me ? "their own" : `${preset.owner}'s`;

const quoted = (key: DetailKey, value: string) => `“${shownValue(key, value)}”`;

/** What an admin puts in a shipped value's place, for every bot that goes by it. `added`: what's new in it. */
export function corrected(
  world: World,
  server: ServerId,
  key: DetailKey,
  text: string,
  added: string | null = null,
): World {
  const shipped = world.presets?.shipped[server];
  if (shipped === undefined) {
    return world;
  }
  if (text === shipped.details[key]) {
    return takenBack(world, server, key);
  }
  const before = shipped.corrections[key]?.text ?? shipped.details[key];
  if (text === before) {
    return world;
  }
  const next = withShipped(world, server, {
    ...shipped,
    corrections: { ...shipped.corrections, [key]: { text, who: world.me, at: world.clock } },
    asks: shipped.asks.filter((one) => one !== key),
  });
  return happened(withRepliesSettled(next), {
    kind: "preset",
    phrase:
      added === null
        ? `corrected ${inWords(key)} in the ${serverOf(server).name} preset for the fleet, from ${quoted(key, before)} to ${quoted(key, text)}`
        : `added ${quoted(key, added)} to what counts as ${inWords(key)} in the ${serverOf(server).name} preset for the fleet, beside ${quoted(key, before)}`,
    bot: null,
  });
}

/** `shipped` without the correction of `key`. */
export const withoutCorrection = (shipped: Shipped, key: DetailKey): Shipped => {
  const { [key]: _gone, ...corrections } = shipped.corrections;
  return { ...shipped, corrections, asks: shipped.asks.filter((one) => one !== key) };
};

/** "Back to the shipped value". */
export function takenBack(world: World, server: ServerId, key: DetailKey): World {
  const shipped = world.presets?.shipped[server];
  const was = shipped?.corrections[key];
  if (shipped === undefined || was === undefined) {
    return world;
  }
  return happened(withRepliesSettled(withShipped(world, server, withoutCorrection(shipped, key))), {
    kind: "preset",
    phrase: `put ${inWords(key)} in the ${serverOf(server).name} preset back to the shipped value, from ${quoted(key, was.text)} to ${quoted(key, shipped.details[key])}`,
    bot: null,
  });
}

/** What the admin says where a new release has a value of its own for one that was corrected. */
export function decided(world: World, server: ServerId, key: DetailKey, takes: boolean): World {
  const shipped = world.presets?.shipped[server];
  if (shipped === undefined || !shipped.asks.includes(key)) {
    return world;
  }
  const { name } = serverOf(server);
  const suggestion = shipped.suggested[key];
  if (takes) {
    return suggestion === undefined
      ? takenBack(world, server, key)
      : happened(withoutSuggestion(world, server, key), {
          kind: "preset",
          phrase: `took version ${shipped.version}'s ${shipped.details[key]} in place of the suggested ${suggestion.text} in the ${name} preset`,
          bot: null,
        });
  }
  const next = { ...shipped, asks: shipped.asks.filter((one) => one !== key) };
  const what =
    suggestion === undefined
      ? `the corrected value for ${inWords(key)}`
      : `the suggested command ${suggestion.text}`;
  return happened(withShipped(world, server, next), {
    kind: "preset",
    phrase: `kept ${what} beside version ${shipped.version} of the ${name} preset`,
    bot: null,
  });
}

/** The command suggested for `key` is no suggestion any more, and no bot types it because of that. */
export function withoutSuggestion(world: World, server: ServerId, key: DetailKey): World {
  const { presets } = world;
  const shipped = presets?.shipped[server];
  if (presets === null || shipped === undefined) {
    return world;
  }
  const { [key]: _gone, ...suggested } = shipped.suggested;
  const asks = shipped.asks.filter((one) => one !== key);
  const isThere = (name: string) =>
    world.bots.some((bot) => bot.name === name && bot.server === server);
  const takes = Object.fromEntries(
    Object.entries(presets.takes).map(([name, { [key]: took, ...others }]) => [
      name,
      isThere(name) || took === undefined ? others : { ...others, [key]: took },
    ]),
  );
  return withPresets(withShipped(world, server, { ...shipped, suggested, asks }), { takes });
}

/** What a person fills in for a preset of their own. */
export type Draft = Pick<OwnPreset, "id" | "name" | "server" | "details" | "copied">;

/** The person keeps a preset of their own: a new one, a copy, or what they changed in one. */
export function kept(world: World, draft: Draft): World {
  const before = world.presets?.own.find((one) => one.id === draft.id);
  if (world.presets === null) {
    return world;
  }
  const { name } = serverOf(draft.server);
  if (before === undefined) {
    const made = { ...draft, owner: world.me, version: 1, shared: false };
    return happened(withOwn(world, made), {
      kind: "preset",
      phrase:
        draft.copied === null
          ? `made the preset “${draft.name}” for ${name}`
          : `made “${draft.name}”, a copy of the ${name} preset`,
      bot: null,
    });
  }
  const keys = differs(draft.details, before.details);
  const next = happened(changedTo(world, { ...before, ...draft }), {
    kind: "preset",
    phrase:
      keys.length === 0
        ? `renamed the preset “${before.name}” to “${draft.name}”`
        : `changed ${keys.map(inWords).join(", ")} in the preset “${draft.name}”`,
    bot: null,
  });
  return next;
}

/** `preset` with a version more, on its owner's own bots at once. Others' bots keep what they have. */
export function changedTo(world: World, preset: OwnPreset): World {
  const now = { ...preset, version: preset.version + 1 };
  let next = withOwn(world, now);
  for (const bot of world.bots) {
    const pick = world.presets?.picks[bot.name];
    if (pick?.id === now.id && ownerOf(world, bot) === now.owner) {
      next = withPick(next, bot.name, pickOf(now, pick.by));
    }
  }
  return withRepliesSettled(next);
}

/** `preset` as it is now, as `by` puts it on a bot. */
export const pickOf = ({ id, name, owner, version, details }: OwnPreset, by: string): Picked => ({
  id,
  name,
  owner,
  version,
  details,
  by,
  kept: null,
  stays: false,
});

/** Everyone in the fleet can pick the preset `id`, or nobody new can. */
export function shared(world: World, id: string, on: boolean): World {
  const preset = world.presets?.own.find((one) => one.id === id);
  if (preset === undefined || preset.shared === on) {
    return world;
  }
  return happened(withOwn(world, { ...preset, shared: on }), {
    kind: "preset",
    phrase: `${on ? "shared the preset" : "stopped sharing the preset"} “${preset.name}” with the fleet`,
    bot: null,
  });
}

/** Someone with Manage puts the preset `id` on the bot `name`; null is the one of its server. */
export function picked(world: World, name: string, id: string | null): World {
  const bot = world.bots.find((one) => one.name === name);
  if (world.presets === null || bot === undefined) {
    return world;
  }
  const preset = world.presets.own.find((one) => one.id === id);
  const shipped = world.presets.shipped[bot.server];
  const now =
    preset !== undefined
      ? `${whose(world, preset)} preset “${preset.name}”`
      : shipped === undefined
        ? "no preset"
        : `the ${serverOf(bot.server).name} preset`;
  return happened(withPick(world, name, preset === undefined ? null : pickOf(preset, world.me)), {
    kind: "preset",
    phrase: `changed what ${name} goes by to ${now}`,
    bot: name,
  });
}

/**
 * What the owner of the preset on `bot` changed since its people accepted it. `asks`: they haven't said
 * anything to that yet. Once they kept the old one nothing asks again, and it can still be taken (D9-11).
 */
export function newsFor(
  world: World,
  bot: Pick<Bot, "name" | "server">,
): { preset: OwnPreset; before: Details; keys: readonly DetailKey[]; asks: boolean } | null {
  const by = goesBy(world, bot);
  if (by.what !== "own") {
    return null;
  }
  const { preset, pick } = by;
  const keys = differs(preset.details, pick.details);
  return keys.length === 0
    ? null
    : { preset, before: pick.details, keys, asks: pick.kept !== preset.version };
}

/** Someone with Manage takes what the owner of the bot's preset changed, or goes on without it. */
export function answered(world: World, name: string, takes: boolean): World {
  const bot = world.bots.find((one) => one.name === name);
  const news = bot === undefined ? null : newsFor(world, bot);
  const pick = world.presets?.picks[name];
  // That the old one stays was said already: nothing new happens.
  if (news === null || pick === undefined || (!takes && !news.asks)) {
    return world;
  }
  const { preset } = news;
  return happened(
    withPick(world, name, takes ? pickOf(preset, world.me) : { ...pick, kept: preset.version }),
    {
      kind: "preset",
      phrase: takes
        ? `accepted what ${preset.owner} changed in “${preset.name}” for ${name}`
        : `kept the old version of “${preset.name}” on ${name}`,
      bot: name,
    },
  );
}

/** Where the original of the copy `preset` says something else than when its owner last looked. */
export function changedInOriginal(
  world: World,
  preset: OwnPreset,
): { now: Details; version: number; keys: readonly DetailKey[] } | null {
  const shipped = world.presets?.shipped[preset.server];
  if (preset.copied === null || shipped === undefined) {
    return null;
  }
  const now = withCorrections(shipped);
  const keys = differs(now, preset.copied.details).filter(
    (key) => now[key] !== preset.details[key],
  );
  return keys.length === 0 ? null : { now, version: shipped.version, keys };
}

/** The owner of a copy takes one value over from the changed original, or leaves their own. */
export function tookOver(world: World, id: string, key: DetailKey, takes: boolean): World {
  const preset = world.presets?.own.find((one) => one.id === id);
  const changed = preset === undefined ? null : changedInOriginal(world, preset);
  if (preset === undefined || preset.copied === null || changed === null) {
    return world;
  }
  const copied = {
    version: changed.version,
    details: { ...preset.copied.details, [key]: changed.now[key] },
  };
  const { name } = serverOf(preset.server);
  const next = takes
    ? changedTo(world, {
        ...preset,
        copied,
        details: { ...preset.details, [key]: changed.now[key] },
      })
    : withOwn(world, { ...preset, copied });
  return happened(next, {
    kind: "preset",
    phrase: takes
      ? `took ${inWords(key)} from the ${name} preset over into “${preset.name}”`
      : `kept the own value for ${inWords(key)} in “${preset.name}”`,
    bot: null,
  });
}

/** Why nobody can look at a server through a bot again yet; null if it's possible. */
export function lookedTooOften(world: World, what: LookAt): { againAt: number } | null {
  const since = world.clock - LOOKS.within;
  const latest = (world.presets?.looked ?? []).filter((one) => one.what === what && one.at > since);
  const first = latest.at(-LOOKS[what]);
  return first === undefined ? null : { againAt: first.at + LOOKS.within };
}

const looked = (world: World, what: LookAt): World =>
  world.presets === null
    ? world
    : withPresets(world, {
        looked: [
          ...world.presets.looked.filter((one) => one.at > world.clock - LOOKS.within),
          { what, at: world.clock },
        ],
      });

const noted = (
  world: World,
  name: string,
  one: { sent: boolean; kind: string; text: string },
): World =>
  withBot(world, name, (bot) =>
    bot.turns === null
      ? bot
      : { ...bot, turns: withExchange(bot.turns, world.clock, { ...one, detail: null }) },
  );

/** Somebody who fills in a preset sees the sidebar of the bot `name`. Its job goes on. */
export function sidebarLooked(world: World, name: string): World {
  const bot = world.bots.find((one) => one.name === name);
  if (bot === undefined || lookedTooOften(world, "sidebar") !== null) {
    return world;
  }
  return happened(
    noted(looked(world, "sidebar"), name, {
      sent: false,
      kind: "look-sidebar",
      text: `Its sidebar, for ${world.me}'s preset`,
    }),
    {
      kind: "preset",
      phrase: `looked at ${serverOf(bot.server).name}'s sidebar through ${name}, to make a preset`,
      bot: name,
    },
  );
}

/** Somebody who fills in a preset has the bot `name` type `command`, to see what opens. */
export function menuLooked(world: World, name: string, command: string): World {
  const bot = world.bots.find((one) => one.name === name);
  if (world.presets === null || bot === undefined || lookedTooOften(world, "menu") !== null) {
    return world;
  }
  const look: Look = {
    bot: name,
    command,
    state: "waits",
    opensAt: world.clock,
    opened: null,
  };
  const first = world.presets.payoutFirst;
  const next = happened(withPresets(looked(world, "menu"), { look, payoutFirst: false }), {
    kind: "preset",
    phrase: `had ${name} type ${command} on ${serverOf(bot.server).name}, to make a preset`,
    bot: name,
  });
  const payout = bot.turns?.plan.tasks.find((one) => one.kind === "payout");
  return first && payout !== undefined
    ? withBot(next, name, (one) =>
        one.turns === null
          ? one
          : { ...one, turns: { ...askedNow(one.turns, payout.key), slowPayout: true } },
      )
    : next;
}

/** Whoever looked is done with it. The bot has long closed the menu. */
export const lookOver = (world: World): World => withPresets(world, { look: null });

/** The command did more than open a menu: the bot isn't on its spot any more, and its job rests (D9-6). */
const toSpawn = (world: World, name: string): World =>
  withBot(world, name, (bot) => (bot.turns === null ? bot : { ...bot, turns: atSpawn(bot.turns) }));

/** How long it takes until a menu is open, in real seconds. */
const OPENS = 1.2;

/** A look a moment later: it waits until the bot is free, types the command, and reads what opens. */
export function looking(world: World): World {
  const look = world.presets?.look;
  if (world.presets === null || look == null || look.state === "open") {
    return world;
  }
  const bot = world.bots.find((one) => one.name === look.bot);
  const turns = bot?.turns;
  if (bot === undefined || turns == null || bot.state !== "online") {
    return withPresets(world, { look: { ...look, state: "open", opened: { what: "gone" } } });
  }
  if (look.state === "waits") {
    const asked = turns.waiting.some((one) => one.clicked);
    if (turns.turn !== null || asked) {
      return world;
    }
    const opensAt = world.clock + OPENS * world.speed;
    const next = noted(world, bot.name, { sent: true, kind: "look-sent", text: look.command });
    return withPresets(
      withBot(next, bot.name, (one) =>
        one.turns === null ? one : { ...one, turns: { ...one.turns, lookedUntil: opensAt } },
      ),
      { look: { ...look, state: "opens", opensAt } },
    );
  }
  if (world.clock < look.opensAt) {
    return world;
  }
  const opened: Opened = openedBy(world.presets.real[bot.server], look.command, bot);
  const next = noted(
    opened.what === "said" && opened.moves ? toSpawn(world, bot.name) : world,
    bot.name,
    {
      sent: false,
      kind: "look-menu",
      text:
        opened.what === "menu"
          ? `The menu “${opened.title}”, for ${world.me}'s preset`
          : opened.what === "said"
            ? opened.text
            : "Nothing",
    },
  );
  return withPresets(next, { look: { ...look, state: "open", opened } });
}

/** The bots `owner` put the preset `id` on: they lose it with the preset. Everybody else's keep it. */
export const losesIt = ({ presets, bots }: World, { id, owner }: OwnPreset): readonly Bot[] =>
  bots.filter(({ name }) => presets?.picks[name]?.id === id && presets.picks[name].by === owner);

/**
 * The preset `id` is deleted by its owner (D9-10). The bots they put it on go back to what ships for their
 * server; on one without that, a job that needs a preset waits. Everybody else's bots keep what they accepted.
 */
export function deleted(world: World, id: string): World {
  const preset = world.presets?.own.find((one) => one.id === id);
  if (world.presets === null || preset === undefined) {
    return world;
  }
  const back = losesIt(world, preset);
  let next = happened(
    withPresets(world, { own: world.presets.own.filter((one) => one !== preset) }),
    {
      kind: "preset",
      phrase: `deleted the preset “${preset.name}”`,
      bot: null,
      who: preset.owner,
    },
  );
  for (const bot of back) {
    const ships = world.presets.shipped[bot.server] !== undefined;
    const now = ships ? `the ${serverOf(bot.server).name} preset` : "no preset";
    next = happened(withPick(next, bot.name, null), {
      kind: "preset",
      phrase: `goes by ${now} from its next turn on: “${preset.name}” was deleted`,
      bot: bot.name,
      byItself: true,
    });
  }
  return triesNow(withRepliesSettled(next), ({ name }) => back.some((one) => one.name === name));
}

/** Nobody should have to wait for the next sale to see what it meets: those of `isOf` that sell try it now. */
export const triesNow = (world: World, isOf: (bot: Bot) => boolean): World => ({
  ...world,
  bots: world.bots.map((bot) => {
    const sells = bot.turns?.plan.tasks.find((one) => one.kind === "sell");
    return !isOf(bot) || bot.state !== "online" || bot.turns === null || sells === undefined
      ? bot
      : {
          ...bot,
          turns: {
            ...bot.turns,
            turn: bot.turns.turn?.kind === "sell" ? null : bot.turns.turn,
            waiting: [...bot.turns.waiting, { key: sells.key, clicked: false }],
          },
        };
  }),
});

/** Someone with Manage says that the bot `name` keeps a preset its owner deleted. */
export function stays(world: World, name: string): World {
  const pick = world.presets?.picks[name];
  return pick === undefined || pick.stays
    ? world
    : happened(withPick(world, name, { ...pick, stays: true }), {
        kind: "preset",
        phrase: `kept ${pick.owner}'s deleted preset “${pick.name}” on ${name}`,
        bot: name,
      });
}

/** What the copy of a deleted preset is called. */
export const copyName = (name: string): string => `My ${name}`.slice(0, 40);

/** Someone with Manage makes the deleted preset on the bot `name` their own, `id`, and it stays there. */
export function madeOwn(world: World, name: string, id: string): World {
  const bot = world.bots.find((one) => one.name === name);
  const by = bot === undefined ? null : goesBy(world, bot);
  if (bot === undefined || by?.what !== "deleted") {
    return world;
  }
  const { pick } = by;
  const made: OwnPreset = {
    id,
    name: copyName(pick.name),
    owner: world.me,
    server: bot.server,
    version: 1,
    details: pick.details,
    shared: false,
    copied: null,
  };
  return happened(withPick(withOwn(world, made), name, pickOf(made, world.me)), {
    kind: "preset",
    phrase: `made “${made.name}”, a copy of ${pick.owner}'s deleted preset, and ${name} goes by it`,
    bot: name,
  });
}

/** What the world starts with. */
export const FIRST_SHIPPED = (details: Details, corrections: Shipped["corrections"]): Shipped => ({
  version: FIRST_VERSION,
  details,
  corrections,
  suggested: {},
  asks: [],
});

/** Who can put right what a job waits for, and where. */
export type Fixer =
  /** The person themselves: in the shipped preset, or in one of their own. */
  | { who: "me"; preset: PresetRef }
  /** An admin, for everyone. */
  | { who: "admin" }
  /** The preset's owner. */
  | { who: "owner"; name: string }
  /** A shipped command: an admin can only suggest another one (D9-8). `me`: the person is one. */
  | { who: "suggests"; me: boolean }
  /** Somebody deleted the preset, so nobody can change it any more (D9-10). */
  | { who: "gone"; name: string }
  /** The bot goes by no preset: who manages it puts one on it. */
  | { who: "none" };

/** Who can put right what `bot` waits for, or what its preset doesn't know yet. */
export function fixerOf(world: World, bot: Bot, key: DetailKey): Fixer {
  const by = goesBy(world, bot);
  const admin = world.persona === "admin";
  switch (by.what) {
    case "own":
      return by.preset.owner === world.me
        ? { who: "me", preset: { own: by.preset.id } }
        : { who: "owner", name: by.preset.owner };
    case "deleted":
      return { who: "gone", name: by.pick.owner };
    case "none":
      return { who: "none" };
    case "shipped":
      return detailOf(key).kind === "command"
        ? { who: "suggests", me: admin }
        : admin
          ? { who: "me", preset: { server: bot.server } }
          : { who: "admin" };
  }
}

/** The bots that wait since `known` doesn't fit their server, with what they see instead. */
export function heldOn(
  world: World,
  isOf: (bot: Bot) => boolean,
): readonly { bot: Bot; key: DetailKey; sees: string }[] {
  return world.bots.filter(isOf).flatMap((bot) => {
    const held = bot.turns?.held;
    if (held == null || bot.state !== "online") {
      return [];
    }
    const server = serverFor(world, bot);
    const now = server === null ? null : misfitOf(held.kind, server.known, server.real);
    return now === null ? [] : [{ bot, key: now.key, sees: now.sees }];
  });
}

/** The same as a title: `The sell menu's title`. */
export const asTitle = (key: DetailKey): string => capital(inWords(key));
