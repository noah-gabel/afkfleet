// D9: what the bar's "Make it happen" does to a server and to the presets: what a person can't cause by
// clicking, since a server, a release, or somebody else of the fleet does it. "Start over" undoes all of it.
import { happened, withBot } from "./change";
import { serverOf } from "./jobs";
import {
  detailsOf,
  withOwn,
  withPick,
  withPresets,
  withRepliesSettled,
  withShipped,
} from "./known";
import {
  answersIn,
  type DetailKey,
  type Details,
  detailOf,
  differs,
  inWords,
  MORE_TEXTS,
  OTHER_PAID,
  type OwnPreset,
  type PresetRef,
  type PresetWorld,
  RELEASE_SAYS,
  RENAMED_SELL,
  type Shipped,
  withCorrections,
} from "./presets";
import {
  corrected,
  deleted,
  pickOf,
  triesNow,
  withoutCorrection,
  withoutSuggestion,
} from "./servers";
import {
  commandSuggested,
  commandTakenBack,
  isDeclined,
  repliesAt,
  replyAdded,
  replySuggested,
} from "./suggest";
import { askedNow } from "./turns";
import type { Bot, ServerId, World } from "./types";

/** What the bar can make happen to a server and to the presets. */
export type MadeToServer =
  | "rename"
  | "fixed"
  | "version"
  | "version-asks"
  | "owner"
  | "payout-answer"
  | "payout-first"
  /** HugoSMP has another name for its sell command: the job holds (D9-8). */
  | "rename-command"
  /** An admin suggests that name, seen by somebody else (D9-8). */
  | "suggest-command"
  /** That admin takes the suggestion back. */
  | "unsuggest-command"
  /** Somebody suggests a payout's answer to the person, the same one once more the next time (D9-7). */
  | "suggest-reply"
  /** Only a player writes something after a payout (D9-7). */
  | "payout-chat"
  /** sam puts a preset nobody else sees on the bot he shares (D9-9). */
  | "private"
  /** The owner of a shared preset deletes it (D9-10). */
  | "owner-deletes";

/** Another admin of the fleet than the signed-in user. */
const OTHER_ADMIN = "sam";
const anotherAdmin = ({ me }: World): string => (me === "alex" ? OTHER_ADMIN : "alex");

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
    case "rename-command":
      return commandRenamed(world);
    case "suggest-command":
      return commandSuggested(world, "hugo", "sell", RENAMED_SELL, anotherAdmin(world));
    case "unsuggest-command":
      return commandTakenBack(world, "hugo", "sell", anotherAdmin(world));
    case "suggest-reply":
      return replyFromSomebody(world);
    case "payout-chat":
      return onlyAPlayer(world);
    case "private":
      return privateOne(world);
    case "owner-deletes":
      return deleted(world, ofAnother(world)?.id ?? "");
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
      return hugo !== undefined && changedByAdmins(hugo).length > 0
        ? null
        : "No value is corrected. Correct one first";
    case "owner":
    case "owner-deletes":
      return ofAnother(world) === undefined
        ? "No bot here goes by a preset that somebody else shared"
        : null;
    case "rename-command":
      return presets.real.hugo.sell === RENAMED_SELL ? "It has already" : null;
    case "suggest-command":
      return presets.real.hugo.sell !== RENAMED_SELL
        ? "Let HugoSMP rename its sell command first"
        : hugo?.details.sell === RENAMED_SELL
          ? "A release brought it already"
          : hugo?.suggested.sell?.text === RENAMED_SELL
            ? "It's suggested already"
            : null;
    case "unsuggest-command":
      return hugo?.suggested.sell === undefined ? "No sell command is suggested" : null;
    case "suggest-reply": {
      const to = suggestedToMe(world);
      return to === null
        ? "Nobody here goes by a preset you can change"
        : to.declined
          ? "You turned that answer down, so it isn't suggested again"
          : to.who === undefined
            ? "It's in the preset, or everybody has suggested it"
            : null;
    }
    case "payout-chat":
      return paysOut(world) === undefined ? "No bot that can pay out is online on HugoSMP" : null;
    case "private":
      return !world.bots.some((bot) => bot.name === SAMS_BOT)
        ? "Only for kim and alex, who see sam's bot"
        : presets.picks[SAMS_BOT]?.id === SAMS_OWN.id
          ? "It goes by it already"
          : null;
    case "payout-answer":
      return answersIn(detailsOf(world, { server: "hugo" })?.paid ?? "").includes(OTHER_PAID.hugo)
        ? "The preset knows that answer already"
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
  return hugoIs(world, { title });
}

/** HugoSMP is another than before from now on. Whoever sells there tries it right away. */
function hugoIs(world: World, change: Partial<Details>): World {
  const { presets } = world;
  if (presets === null) {
    return world;
  }
  const real = { ...presets.real, hugo: { ...presets.real.hugo, ...change } };
  return triesNow(withPresets(world, { real }), (bot) => bot.server === "hugo");
}

/** HugoSMP has another name for the command that opens its sell menu. */
const commandRenamed = (world: World): World => hugoIs(world, { sell: RENAMED_SELL });

/** Whom a payout's answer could be suggested to here, and who hasn't done that yet. */
function suggestedToMe(
  world: World,
): { preset: PresetRef; server: ServerId; who: string | undefined; declined: boolean } | null {
  const own = world.presets?.own.find((one) => one.owner === world.me && one.shared);
  const server = world.persona === "admin" ? "hugo" : own?.server;
  if (server === undefined) {
    return null;
  }
  const preset: PresetRef =
    world.persona === "admin" || own === undefined ? { server } : { own: own.id };
  const text = OTHER_PAID[server];
  const by = repliesAt(world, preset).find((one) => one.text === text)?.by ?? [];
  const isOver = answersIn(detailsOf(world, preset)?.paid ?? "").includes(text);
  const who = isOver
    ? undefined
    : ["kim", "alex", "sam"].find((name) => name !== world.me && !by.includes(name));
  return { preset, server, who, declined: isDeclined(world, { preset, text }) };
}

/** Somebody's payout got an answer their preset doesn't know, and they said that it arrived. */
function replyFromSomebody(world: World): World {
  const to = suggestedToMe(world);
  if (world.presets === null || to?.who === undefined) {
    return world;
  }
  const { preset, server, who } = to;
  const text = OTHER_PAID[server];
  const real = { ...world.presets.real, [server]: { ...world.presets.real[server], paid: text } };
  return replySuggested(withPresets(world, { real }), { preset, text }, who);
}

/** A bot pays out on HugoSMP, the server says nothing to that, and a player writes something. */
function onlyAPlayer(world: World): World {
  const bot = paysOut(world);
  const payout = bot?.turns?.plan.tasks.find((one) => one.kind === "payout");
  return bot === undefined || payout === undefined
    ? world
    : withBot(world, bot.name, (one) =>
        one.turns === null
          ? one
          : { ...one, turns: { ...askedNow(one.turns, payout.key), noReceipt: true } },
      );
}

/** sam's bot, which kim and alex see. */
const SAMS_BOT = "Miner_2";
/** A preset of sam's that he shares with nobody. */
const SAMS_OWN = {
  id: "own-sam-2",
  name: "Quarry shift",
  owner: OTHER_ADMIN,
  server: "hugo",
  version: 1,
  shared: false,
  copied: null,
} as const;

/** sam puts a preset of his own on his bot, and shares it with nobody. */
function privateOne(world: World): World {
  const { presets } = world;
  if (presets === null) {
    return world;
  }
  const details = { ...presets.real.hugo, balance: "/bal", auction: "/auction" };
  const preset = { ...SAMS_OWN, details };
  return happened(withPick(withOwn(world, preset), SAMS_BOT, pickOf(preset, OTHER_ADMIN)), {
    kind: "preset",
    phrase: `changed what ${SAMS_BOT} goes by to their own preset “${preset.name}”`,
    bot: SAMS_BOT,
    who: OTHER_ADMIN,
  });
}

/** HugoSMP confirms a payout in other words, and a bot pays out right then. */
function otherAnswer(world: World): World {
  const { presets } = world;
  const bot = paysOut(world);
  const payout = bot?.turns?.plan.tasks.find((one) => one.kind === "payout");
  if (presets === null || bot === undefined || payout === undefined) {
    return world;
  }
  const real = { ...presets.real, hugo: { ...presets.real.hugo, paid: OTHER_PAID.hugo } };
  return withBot(withPresets(world, { real }), bot.name, (one) =>
    one.turns === null ? one : { ...one, turns: askedNow(one.turns, payout.key) },
  );
}

/** A text of someone else's login that `details` don't have yet. */
const moreText = (details: Details): string | null =>
  MORE_TEXTS.find((text) => !details.elsewhere.split("\n").includes(text)) ?? null;

/** What an admin put, or suggests, in the place of a shipped value, the commands first. */
const changedByAdmins = ({ suggested, corrections }: Shipped): readonly DetailKey[] =>
  [...Object.keys(suggested), ...Object.keys(corrections)] as DetailKey[];

/**
 * afkfleet is updated, and brings a new version of HugoSMP's preset: another text for someone else's login,
 * and what the server's sell command and its menu are called by now. `asks`: it also says something else
 * about a value that's corrected, or a command that's suggested.
 */
function newVersion(world: World, asks: boolean): World {
  const old = world.presets?.shipped.hugo;
  if (world.presets === null || old === undefined) {
    return world;
  }
  const text = moreText(old.details);
  const details = {
    ...old.details,
    sell: world.presets.real.hugo.sell,
    title: world.presets.real.hugo.title,
    elsewhere: text === null ? old.details.elsewhere : `${old.details.elsewhere}\n${text}`,
  };
  const [key] = asks ? changedByAdmins(old) : [];
  if (key !== undefined) {
    const says = RELEASE_SAYS[key] ?? details[key];
    details[key] = says === details[key] ? `${says} now` : says;
  }
  return arrived(world, old, details);
}

/**
 * `details` ship from now on. A correction stays, unless the release says the same by now; where it says
 * something new about a corrected value, an admin is asked. The same goes for a suggested command, and with
 * one that ships by now every bot types it, whoever had accepted it (the design track's reading in D9-8).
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
  // Who typed a command that's shipped by now, of a suggestion that was taken back: it's the preset's again.
  const takes = Object.fromEntries(
    Object.entries(world.presets?.takes ?? {}).map(([bot, took]) => [
      bot,
      Object.fromEntries(
        Object.entries(took).filter(([key, text]) => details[key as DetailKey] !== text),
      ),
    ]),
  );
  const ends: DetailKey[] = [];
  for (const key of Object.keys(old.suggested) as DetailKey[]) {
    if (old.suggested[key]?.text === details[key]) {
      ends.push(key);
    } else if (details[key] !== old.details[key] || old.asks.includes(key)) {
      asks.push(key);
    }
  }
  shipped = { ...shipped, asks };
  const brought = ends.reduce(
    (now, key) => withoutSuggestion(now, "hugo", key),
    withPresets(withShipped(world, "hugo", shipped), { takes }),
  );
  let next = happened(withRepliesSettled(brought), {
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
function toPutRight({ shipped, real }: PresetWorld): readonly DetailKey[] {
  if (shipped.hugo === undefined) {
    return [];
  }
  const known = withCorrections(shipped.hugo);
  return differs(known, real.hugo).filter((key) =>
    // Another answer beside the server's is nothing to put right.
    key === "paid"
      ? !answersIn(known.paid).includes(real.hugo.paid)
      : key !== "elsewhere" && detailOf(key).kind !== "command",
  );
}

/** Another admin puts right what the fleet's preset says of HugoSMP: a normal user only sees it end. */
function fixedByAnother(world: World): World {
  const { presets } = world;
  if (presets === null) {
    return world;
  }
  let next: World = { ...world, me: OTHER_ADMIN };
  for (const key of toPutRight(presets)) {
    const is = presets.real.hugo[key];
    next =
      key === "paid"
        ? replyAdded({ ...next, persona: "admin" }, { preset: { server: "hugo" }, text: is })
        : corrected(next, "hugo", key, is);
  }
  return { ...next, me: world.me, persona: world.persona };
}

/** A preset that somebody else shared, and that people here put on a bot. */
const ofAnother = (world: World): OwnPreset | undefined =>
  world.presets?.own.find(
    (preset) =>
      preset.owner !== world.me &&
      Object.values(world.presets?.picks ?? {}).some(
        (pick) => pick.id === preset.id && pick.by !== preset.owner,
      ),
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
    who: preset.owner,
  });
}
