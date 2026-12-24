// D9: how the fake fleet's knowledge of its servers changes. A server renames something, a new release
// brings a new version of a preset, an admin corrects a value for everyone, a person changes their own
// preset or puts one on a bot, somebody looks at a menu through a bot. Each of them leaves its line in the
// timeline or in the audit log. The bots take what's new at their next turn, without a restart.
import { capital } from "../format";
import { happened, withBot } from "./change";
import { serverOf } from "./jobs";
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
  MORE_TEXTS,
  misfitOf,
  NO_DETAILS,
  type Opened,
  OTHER_PAID,
  type OwnPreset,
  openedBy,
  type Picked,
  type PresetWorld,
  RELEASE_SAYS,
  type Shipped,
  shownValue,
  withCorrections,
} from "./presets";
import { askedNow, withExchange } from "./turns";
import type { Bot, ServerId, World } from "./types";

/** What the bar can make happen to a server and to the presets. */
export type MadeToServer =
  | "rename"
  | "fixed"
  | "version"
  | "version-asks"
  | "owner"
  | "payout-answer"
  | "payout-first";

/** Another admin of the fleet than the signed-in user. */
const OTHER_ADMIN = "sam";

const withPresets = (world: World, change: Partial<PresetWorld>): World =>
  world.presets === null ? world : { ...world, presets: { ...world.presets, ...change } };

const withShipped = (world: World, server: ServerId, shipped: Shipped): World =>
  world.presets === null
    ? world
    : withPresets(world, { shipped: { ...world.presets.shipped, [server]: shipped } });

const withOwn = (world: World, preset: OwnPreset): World =>
  world.presets === null
    ? world
    : withPresets(world, {
        own: world.presets.own.some((one) => one.id === preset.id)
          ? world.presets.own.map((one) => (one.id === preset.id ? preset : one))
          : [...world.presets.own, preset],
      });

const withPick = (world: World, bot: string, picked: Picked | null): World => {
  if (world.presets === null) {
    return world;
  }
  const { [bot]: _before, ...picks } = world.presets.picks;
  return withPresets(world, { picks: picked === null ? picks : { ...picks, [bot]: picked } });
};

/** Whose bot it is. */
export const ownerOf = ({ me }: Pick<World, "me">, bot: Pick<Bot, "sharedBy">): string =>
  bot.sharedBy ?? me;

/** `sam's`, in the middle of a sentence. */
const whose = ({ me }: World, preset: OwnPreset): string =>
  preset.owner === me ? "their own" : `${preset.owner}'s`;

/** What `bot` goes by: the preset somebody picked for it, or the one that ships for its server. */
export function knownTo({ presets }: World, bot: Pick<Bot, "name" | "server">): Details {
  const picked = presets?.picks[bot.name];
  const shipped = presets?.shipped[bot.server];
  return picked?.details ?? (shipped === undefined ? NO_DETAILS : withCorrections(shipped));
}

/** What `bot` goes by on its server, and how the server really is; null outside D9. */
export function serverFor(
  world: World,
  bot: Pick<Bot, "name" | "server">,
): { name: string; known: Details; real: Details } | null {
  return world.presets === null
    ? null
    : {
        name: serverOf(bot.server).name,
        known: knownTo(world, bot),
        real: world.presets.real[bot.server],
      };
}

/** The preset `bot` goes by, by its name; its server's where it goes by none. */
export function nameOfPreset({ presets }: World, bot: Pick<Bot, "name" | "server">): string {
  const id = presets?.picks[bot.name]?.id;
  return presets?.own.find((one) => one.id === id)?.name ?? serverOf(bot.server).name;
}

const quoted = (key: DetailKey, value: string) => `“${shownValue(key, value)}”`;

/** What an admin puts in a shipped value's place, for every bot that goes by it. */
export function corrected(world: World, server: ServerId, key: DetailKey, text: string): World {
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
  return happened(next, {
    kind: "preset",
    phrase: `corrected ${inWords(key)} in the ${serverOf(server).name} preset for the fleet, from ${quoted(key, before)} to ${quoted(key, text)}`,
    bot: null,
  });
}

const withoutCorrection = (shipped: Shipped, key: DetailKey): Shipped => {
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
  return happened(withShipped(world, server, withoutCorrection(shipped, key)), {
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
  if (takes) {
    return takenBack(world, server, key);
  }
  const next = { ...shipped, asks: shipped.asks.filter((one) => one !== key) };
  const { name } = serverOf(server);
  return happened(withShipped(world, server, next), {
    kind: "preset",
    phrase: `kept the corrected value for ${inWords(key)} beside version ${shipped.version} of the ${name} preset`,
    bot: null,
  });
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
function changedTo(world: World, preset: OwnPreset): World {
  const now = { ...preset, version: preset.version + 1 };
  let next = withOwn(world, now);
  for (const bot of world.bots) {
    if (world.presets?.picks[bot.name]?.id === now.id && ownerOf(world, bot) === now.owner) {
      next = withPick(next, bot.name, pickOf(now));
    }
  }
  return next;
}

const pickOf = ({ id, version, details }: OwnPreset): Picked => ({
  id,
  version,
  details,
  kept: null,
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
  return happened(withPick(world, name, preset === undefined ? null : pickOf(preset)), {
    kind: "preset",
    phrase: `changed what ${name} goes by to ${now}`,
    bot: name,
  });
}

/** What the owner of the preset on `bot` changed since, that its people haven't said anything to. */
export function newsFor(
  world: World,
  bot: Pick<Bot, "name" | "sharedBy">,
): { preset: OwnPreset; keys: readonly DetailKey[] } | null {
  const pick = world.presets?.picks[bot.name];
  const preset = world.presets?.own.find((one) => one.id === pick?.id);
  if (pick === undefined || preset === undefined || pick.kept === preset.version) {
    return null;
  }
  const keys = differs(preset.details, pick.details);
  return keys.length === 0 ? null : { preset, keys };
}

/** Someone with Manage takes what the owner of the bot's preset changed, or goes on without it. */
export function answered(world: World, name: string, takes: boolean): World {
  const bot = world.bots.find((one) => one.name === name);
  const news = bot === undefined ? null : newsFor(world, bot);
  const pick = world.presets?.picks[name];
  if (news === null || pick === undefined) {
    return world;
  }
  const { preset } = news;
  return happened(
    withPick(world, name, takes ? pickOf(preset) : { ...pick, kept: preset.version }),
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
    const next = noted(world, bot.name, { sent: true, kind: look.command, text: look.command });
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
  const next = noted(world, bot.name, {
    sent: false,
    kind: "look-menu",
    text:
      opened.what === "menu"
        ? `The menu “${opened.title}”, for ${world.me}'s preset`
        : opened.what === "said"
          ? opened.text
          : "Nothing",
  });
  return withPresets(next, { look: { ...look, state: "open", opened } });
}

export function madeToServer(world: World, what: MadeToServer): World {
  switch (what) {
    case "rename":
      return renamed(world);
    case "fixed":
      return fixedByAnother(world);
    case "version":
      return newVersion(world, false);
    case "version-asks":
      return newVersion(world, true);
    case "owner":
      return ownerChanges(world);
    case "payout-answer":
      return otherAnswer(world);
    case "payout-first":
      return withPresets(world, { payoutFirst: true });
  }
}

/** A bot on HugoSMP that can pay out now, the one whose page is open first. */
const paysOut = (world: World): Bot | undefined =>
  world.bots
    .filter(
      (bot) =>
        bot.server === "hugo" &&
        bot.state === "online" &&
        bot.balance > 0 &&
        bot.turns?.unsure === null &&
        bot.turns.plan.tasks.some((one) => one.kind === "payout"),
    )
    .toSorted((one, other) => Number(other.name === world.open) - Number(one.name === world.open))
    .at(0);

/** Why `what` can't happen now; null if it can. */
export function cannotMakeToServer(world: World, what: MadeToServer): string | null {
  const { presets } = world;
  if (presets === null) {
    return "Only in topic D9";
  }
  const { hugo } = presets.shipped;
  switch (what) {
    case "rename":
      return null;
    case "fixed":
      return toPutRight(presets).length > 0 ? null : "There's nothing to put right";
    case "version":
      return hugo !== undefined && moreText(hugo.details) !== null
        ? null
        : "It has nothing new to bring";
    case "version-asks":
      return hugo !== undefined && Object.keys(hugo.corrections).length > 0
        ? null
        : "No value is corrected. Correct one first";
    case "owner":
      return ofAnother(world) === undefined
        ? "No bot here goes by a preset that somebody else made"
        : null;
    case "payout-answer":
      return presets.real.hugo.paid === OTHER_PAID
        ? "It does already"
        : paysOut(world) === undefined
          ? "No bot that can pay out is online on HugoSMP"
          : null;
    case "payout-first":
      return presets.payoutFirst
        ? "It will: open a menu"
        : paysOut(world) === undefined
          ? "No bot that can pay out is online on HugoSMP"
          : null;
  }
}

/** HugoSMP renames its sell menu. Every bot that sells there finds out at its next sale. */
function renamed(world: World): World {
  const { presets } = world;
  if (presets === null) {
    return world;
  }
  const { hugo } = presets.real;
  const last = Number(/ (\d+)$/.exec(hugo.title)?.[1] ?? 1);
  const title = `${hugo.title.replace(/ \d+$/, "")} ${last + 1}`;
  const next = withPresets(world, { real: { ...presets.real, hugo: { ...hugo, title } } });
  // Nobody should have to wait for the next sale: whoever sells tries it now.
  return {
    ...next,
    bots: next.bots.map((bot) => {
      const sells = bot.turns?.plan.tasks.find((one) => one.kind === "sell");
      return bot.server !== "hugo" ||
        bot.state !== "online" ||
        bot.turns === null ||
        sells === undefined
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
  };
}

/** HugoSMP confirms a payout in other words, and a bot pays out right then. */
function otherAnswer(world: World): World {
  const { presets } = world;
  const bot = paysOut(world);
  const payout = bot?.turns?.plan.tasks.find((one) => one.kind === "payout");
  if (presets === null || bot === undefined || payout === undefined) {
    return world;
  }
  const real = { ...presets.real, hugo: { ...presets.real.hugo, paid: OTHER_PAID } };
  return withBot(withPresets(world, { real }), bot.name, (one) =>
    one.turns === null ? one : { ...one, turns: askedNow(one.turns, payout.key) },
  );
}

/** A text of someone else's login that `details` don't have yet. */
const moreText = (details: Details): string | null =>
  MORE_TEXTS.find((text) => !details.elsewhere.split("\n").includes(text)) ?? null;

/**
 * afkfleet is updated, and brings a new version of HugoSMP's preset: another text for someone else's login,
 * and what the server's menu is called by now. `asks`: it also says something else about a corrected value.
 */
function newVersion(world: World, asks: boolean): World {
  const old = world.presets?.shipped.hugo;
  if (world.presets === null || old === undefined) {
    return world;
  }
  const text = moreText(old.details);
  const details = {
    ...old.details,
    title: world.presets.real.hugo.title,
    elsewhere: text === null ? old.details.elsewhere : `${old.details.elsewhere}\n${text}`,
  };
  const [key] = asks ? (Object.keys(old.corrections) as DetailKey[]) : [];
  if (key !== undefined) {
    const says = RELEASE_SAYS[key] ?? details[key];
    details[key] = says === details[key] ? `${says} now` : says;
  }
  return arrived(world, old, details);
}

/**
 * `details` ship from now on. A correction stays, unless the release says the same by now; where it says
 * something new about a corrected value, an admin is asked.
 */
function arrived(world: World, old: Shipped, details: Details): World {
  const { name } = serverOf("hugo");
  let shipped: Shipped = { ...old, version: old.version + 1, details };
  const asks: DetailKey[] = [];
  for (const key of Object.keys(old.corrections) as DetailKey[]) {
    if (old.corrections[key]?.text === details[key]) {
      shipped = withoutCorrection(shipped, key);
    } else if (details[key] !== old.details[key] || old.asks.includes(key)) {
      asks.push(key);
    }
  }
  shipped = { ...shipped, asks };
  let next = happened(withShipped(world, "hugo", shipped), {
    kind: "preset",
    phrase: `was updated and brought version ${shipped.version} of the ${name} preset`,
    bot: null,
    subject: "afkfleet",
  });
  for (const bot of next.bots) {
    const goesByIt = next.presets?.picks[bot.name] === undefined && bot.server === "hugo";
    if (goesByIt && bot.state === "online") {
      next = happened(next, {
        kind: "preset",
        phrase: `goes by version ${shipped.version} of the ${name} preset now`,
        bot: bot.name,
        byItself: true,
      });
    }
  }
  return next;
}

/** What an admin can put right in HugoSMP's shipped preset: what bots read there, and is otherwise. */
const toPutRight = ({ shipped, real }: PresetWorld): readonly DetailKey[] =>
  shipped.hugo === undefined
    ? []
    : differs(withCorrections(shipped.hugo), real.hugo).filter(
        (key) => key !== "elsewhere" && detailOf(key).kind !== "command",
      );

/** Another admin puts right what the fleet's preset says of HugoSMP: a normal user only sees it end. */
function fixedByAnother(world: World): World {
  const { presets } = world;
  if (presets === null) {
    return world;
  }
  let next: World = { ...world, me: OTHER_ADMIN };
  for (const key of toPutRight(presets)) {
    next = corrected(next, "hugo", key, presets.real.hugo[key]);
  }
  return { ...next, me: world.me };
}

/** A preset that somebody else made and one of the bots here goes by. */
const ofAnother = (world: World): OwnPreset | undefined =>
  world.presets?.own.find(
    (preset) =>
      preset.owner !== world.me &&
      Object.values(world.presets?.picks ?? {}).some((pick) => pick.id === preset.id),
  );

/** What the owner of a shared preset changes in it: a command, and a text. */
const OWNERS_CHANGES: readonly Partial<Details>[] = [
  {
    balance: "/bal",
    elsewhere: "You are online from another place\nAnother session took your seat",
  },
  { balance: "/balance", elsewhere: "You are online from another place" },
];

/** The owner of a shared preset changes it: the bots of others keep the old one until it's accepted. */
function ownerChanges(world: World): World {
  const preset = ofAnother(world);
  if (preset === undefined) {
    return world;
  }
  const change = OWNERS_CHANGES[preset.details.balance === "/bal" ? 1 : 0] ?? {};
  const details = { ...preset.details, ...change };
  const keys = differs(details, preset.details);
  return happened(withOwn(world, { ...preset, version: preset.version + 1, details }), {
    kind: "preset",
    phrase: `changed ${keys.map(inWords).join(", ")} in the preset “${preset.name}”`,
    bot: null,
    subject: preset.owner,
  });
}

/** Whoever says what became of a payout whose answer nobody knew. */
export function payoutAnswered(world: World, name: string, arrived: boolean): World {
  const unsure = world.bots.find((one) => one.name === name)?.turns?.unsure;
  if (unsure == null) {
    return world;
  }
  return happened(
    withBot(world, name, (bot) =>
      bot.turns === null
        ? bot
        : { ...bot, turns: { ...bot.turns, unsure: arrived ? null : { ...unsure, left: true } } },
    ),
    {
      kind: "payout",
      phrase: arrived
        ? `said that ${name}'s payout arrived: it pays out again`
        : `left ${name}'s payouts stopped`,
      bot: name,
    },
  );
}

/** What the world starts with. */
export const FIRST_SHIPPED = (details: Details, corrections: Shipped["corrections"]): Shipped => ({
  version: FIRST_VERSION,
  details,
  corrections,
  asks: [],
});

/** Who can put right what a job waits for, and where. */
export type Fixer =
  /** The person themselves: in the shipped preset, or in one of their own. */
  | { who: "me"; preset: { server: ServerId } | { own: string } }
  /** An admin, for everyone. */
  | { who: "admin" }
  /** The preset's owner. */
  | { who: string; preset: { own: string } }
  /** A shipped command: only a release, or a copy of one's own. */
  | { who: "release" };

/** Who can put right what `bot` waits for: its preset's owner, an admin, or only a new release. */
export function fixerOf(world: World, bot: Bot, key: DetailKey): Fixer {
  const pick = world.presets?.picks[bot.name];
  const preset = world.presets?.own.find((one) => one.id === pick?.id);
  if (preset !== undefined) {
    const own = { own: preset.id };
    return preset.owner === world.me
      ? { who: "me", preset: own }
      : { who: preset.owner, preset: own };
  }
  if (detailOf(key).kind === "command") {
    return { who: "release" };
  }
  return world.persona === "admin"
    ? { who: "me", preset: { server: bot.server } }
    : { who: "admin" };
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
