// D9: what the bar's "Make it happen" does to a server and to the presets: what a person can't cause by
// clicking, since a server, a release, or somebody else of the fleet does it. "Start over" undoes all of it.
import { happened, withBot } from "./change";
import { serverOf } from "./jobs";
import { withOwn, withPresets, withShipped } from "./known";
import {
  type DetailKey,
  type Details,
  detailOf,
  differs,
  inWords,
  MORE_TEXTS,
  OTHER_PAID,
  type OwnPreset,
  type PresetWorld,
  RELEASE_SAYS,
  type Shipped,
  withCorrections,
} from "./presets";
import { corrected, withoutCorrection } from "./servers";
import { askedNow } from "./turns";
import type { Bot, World } from "./types";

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
