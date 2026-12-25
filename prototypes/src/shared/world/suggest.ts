// D9: what one person suggests and another one takes. A payout's answer that a preset doesn't know goes to
// whoever may change that preset (D9-7), and a renamed command from an admin to whoever holds Manage on a bot
// (D9-8). A suggestion by itself changes no preset and no bot.
import { happened, withBot } from "./change";
import { serverOf } from "./jobs";
import {
  detailsOf,
  goesBy,
  isSameRef,
  knownTo,
  refFor,
  withPresets,
  withRepliesSettled,
  withShipped,
} from "./known";
import {
  answersIn,
  type DetailKey,
  detailOf,
  inWords,
  type PresetRef,
  type Reply,
  withAnswer,
  withBlanks,
  wrongIn,
} from "./presets";
import { changedTo, corrected } from "./servers";
import type { Bot, ServerId, World } from "./types";

/** Whether the person may change the preset `ref`: an admin a shipped one, its owner any other. */
export function mayChange(world: World, ref: PresetRef): boolean {
  return "own" in ref
    ? world.presets?.own.some((one) => one.id === ref.own && one.owner === world.me) === true
    : world.persona === "admin";
}

/** What's suggested as the answer to a payout in the preset `ref`, for who may change it. */
export const repliesAt = (world: World, ref: PresetRef): readonly Reply[] =>
  mayChange(world, ref)
    ? (world.presets?.replies ?? []).filter((one) => isSameRef(one.preset, ref))
    : [];

/** How many of them wait for the person. */
export const repliesWaiting = (world: World): number =>
  (world.presets?.replies ?? []).filter((one) => mayChange(world, one.preset)).length;

/** `the HugoSMP preset`, or `the preset “My HugoSMP”`. */
function presetWords({ presets }: World, ref: PresetRef): string {
  return "own" in ref
    ? `the preset “${presets?.own.find((one) => one.id === ref.own)?.name ?? ""}”`
    : `the ${serverOf(ref.server).name} preset`;
}

/**
 * What the server answered to the payout of `bot` that nobody can tell about, as it would be suggested: who
 * was paid and how much are blanks before anybody else sees it. Null where there's nothing to suggest: only
 * a player wrote something, the line can't be told from any other, or nobody can change the preset.
 */
export function replyOf(world: World, bot: Bot): { preset: PresetRef; text: string } | null {
  const unsure = bot.turns?.unsure;
  const preset = refFor(world, bot);
  if (unsure == null || unsure.from !== null || preset === null) {
    return null;
  }
  const text = withBlanks("paid", unsure.said, [unsure.to]);
  return text === null ? null : { preset, text };
}

/** Whether whoever may change the preset `preset` said that `text` is no answer to a payout. */
export const isDeclined = (
  world: World,
  { preset, text }: Pick<Reply, "preset" | "text">,
): boolean =>
  world.presets?.declined.some((one) => one.text === text && isSameRef(one.preset, preset)) ===
  true;

/**
 * `who` suggests `text` as the answer to a payout. The same sentence again is no second suggestion, and one
 * that was turned down doesn't come back.
 */
export function replySuggested(
  world: World,
  { preset, text }: Pick<Reply, "preset" | "text">,
  who: string,
): World {
  if (world.presets === null || isDeclined(world, { preset, text })) {
    return world;
  }
  const isIt = (one: Reply) => one.text === text && isSameRef(one.preset, preset);
  const before = world.presets.replies.find(isIt);
  if (before?.by.includes(who) || answersIn(detailsOf(world, preset)?.paid ?? "").includes(text)) {
    return world;
  }
  const reply = { preset, text, by: [...(before?.by ?? []), who], at: world.clock };
  const next = withPresets(world, {
    replies: [...world.presets.replies.filter((one) => !isIt(one)), reply],
  });
  return happened(next, {
    kind: "preset",
    phrase: `suggested “${text}” as the server's answer to a payout in ${presetWords(world, preset)}`,
    bot: null,
    who,
  });
}

/** "Add it": whoever may change the preset takes the sentence into it, beside the answers it has. */
export function replyAdded(world: World, { preset, text }: Pick<Reply, "preset" | "text">): World {
  if (!mayChange(world, preset)) {
    return world;
  }
  if ("server" in preset) {
    const now = detailsOf(world, preset)?.paid ?? "";
    return corrected(world, preset.server, "paid", withAnswer(now, text), text);
  }
  const own = world.presets?.own.find((one) => one.id === preset.own);
  return own === undefined
    ? world
    : happened(
        withRepliesSettled(
          changedTo(world, {
            ...own,
            details: { ...own.details, paid: withAnswer(own.details.paid, text) },
          }),
        ),
        {
          kind: "preset",
          phrase: `added “${text}” to what counts as ${inWords("paid")} in the preset “${own.name}”`,
          bot: null,
        },
      );
}

/** "Don't add it": the suggestion goes, and the preset stays as it is. */
export function replyDeclined(
  world: World,
  { preset, text }: Pick<Reply, "preset" | "text">,
): World {
  if (world.presets === null || !mayChange(world, preset)) {
    return world;
  }
  const isIt = (one: Reply) => one.text === text && isSameRef(one.preset, preset);
  return happened(
    withPresets(world, {
      replies: world.presets.replies.filter((one) => !isIt(one)),
      declined: [...world.presets.declined, { preset, text }],
    }),
    {
      kind: "preset",
      phrase: `turned down “${text}” as the server's answer to a payout in ${presetWords(world, preset)}`,
      bot: null,
    },
  );
}

/**
 * Whoever says what became of a payout whose answer nobody knew. That it arrived also suggests that answer to
 * whoever may add it; that it stays stopped suggests nothing.
 */
export function payoutAnswered(world: World, name: string, arrived: boolean): World {
  const bot = world.bots.find((one) => one.name === name);
  const unsure = bot?.turns?.unsure;
  if (bot === undefined || unsure == null) {
    return world;
  }
  const reply = arrived ? replyOf(world, bot) : null;
  const next = happened(
    withBot(world, name, (one) =>
      one.turns === null
        ? one
        : { ...one, turns: { ...one.turns, unsure: arrived ? null : { ...unsure, left: true } } },
    ),
    {
      kind: "payout",
      phrase: arrived
        ? `said that ${name}'s payout arrived: it pays out again`
        : `left ${name}'s payouts stopped`,
      bot: name,
    },
  );
  return reply === null ? next : replySuggested(next, reply, world.me);
}

/** An admin suggests the command `text` in the place of a shipped one. No bot changes because of that. */
export function commandSuggested(
  world: World,
  server: ServerId,
  key: DetailKey,
  text: string,
  who: string = world.me,
): World {
  const shipped = world.presets?.shipped[server];
  const isCommand = detailOf(key).kind === "command" && text !== "" && wrongIn(key, text) === null;
  const isNew = text !== shipped?.details[key] && text !== shipped?.suggested[key]?.text;
  if (shipped === undefined || !isCommand || !isNew) {
    return world;
  }
  const next = withShipped(world, server, {
    ...shipped,
    suggested: { ...shipped.suggested, [key]: { text, who, at: world.clock } },
    asks: shipped.asks.filter((one) => one !== key),
  });
  return happened(next, {
    kind: "preset",
    phrase: `suggested ${text} in place of ${shipped.details[key]} in the ${serverOf(server).name} preset`,
    bot: null,
    who,
  });
}

/**
 * An admin takes back the command suggested for `key`: nobody is offered it any more. A bot whose people
 * accepted it keeps it, and says so (`leftCommands`).
 */
export function commandTakenBack(
  world: World,
  server: ServerId,
  key: DetailKey,
  who: string = world.me,
): World {
  const shipped = world.presets?.shipped[server];
  const was = shipped?.suggested[key];
  if (shipped === undefined || was === undefined) {
    return world;
  }
  const { [key]: _gone, ...suggested } = shipped.suggested;
  return happened(
    withShipped(world, server, {
      ...shipped,
      suggested,
      asks: shipped.asks.filter((one) => one !== key),
    }),
    {
      kind: "preset",
      phrase: `took back the suggested ${was.text} in place of ${shipped.details[key]} in the ${serverOf(server).name} preset`,
      bot: null,
      who,
    },
  );
}

/** A command `bot` types since its people accepted it, though it isn't suggested any more. */
export interface LeftCommand {
  key: DetailKey;
  text: string;
  /** What the preset has in its place. */
  ships: string;
}

export function leftCommands(world: World, bot: Bot): readonly LeftCommand[] {
  const by = goesBy(world, bot);
  const took = world.presets?.takes[bot.name] ?? {};
  return by.what !== "shipped"
    ? []
    : (Object.keys(took) as DetailKey[]).flatMap((key) => {
        const text = took[key];
        const ships = by.shipped.details[key];
        return text === undefined || text === by.shipped.suggested[key]?.text || text === ships
          ? []
          : [{ key, text, ships }];
      });
}

/** Someone with Manage lets the bot `name` type what the preset says for `key` again. */
export function commandLeft(world: World, key: DetailKey, name: string): World {
  const bot = world.bots.find((one) => one.name === name);
  const left =
    bot === undefined ? undefined : leftCommands(world, bot).find((one) => one.key === key);
  if (left === undefined || world.presets === null) {
    return world;
  }
  const { [key]: _gone, ...others } = world.presets.takes[name] ?? {};
  return happened(withPresets(world, { takes: { ...world.presets.takes, [name]: others } }), {
    kind: "preset",
    phrase: `went back from ${left.text} to the preset's ${left.ships} for ${name}`,
    bot: name,
  });
}

/** A command an admin suggests that a bot doesn't type yet, and what it types in its place now. */
export interface Suggestion {
  key: DetailKey;
  text: string;
  now: string;
}

/** What's suggested to whoever holds Manage on `bot`, which goes by the preset that ships. */
export function suggestedTo(world: World, bot: Bot): readonly Suggestion[] {
  const by = goesBy(world, bot);
  if (by.what !== "shipped") {
    return [];
  }
  const known = knownTo(world, bot);
  return (Object.keys(by.shipped.suggested) as DetailKey[]).flatMap((key) => {
    const text = by.shipped.suggested[key]?.text;
    return text === undefined || text === known[key] ? [] : [{ key, text, now: known[key] }];
  });
}

/** Someone with Manage on `names` lets them all type the command suggested for `key`. */
export function commandTaken(world: World, key: DetailKey, names: readonly string[]): World {
  let next = world;
  for (const bot of world.bots.filter((one) => names.includes(one.name))) {
    const one = suggestedTo(world, bot).find((suggestion) => suggestion.key === key);
    if (one !== undefined && next.presets !== null) {
      const { takes } = next.presets;
      next = happened(
        withPresets(next, {
          takes: { ...takes, [bot.name]: { ...takes[bot.name], [key]: one.text } },
        }),
        {
          kind: "preset",
          phrase: `accepted the suggested ${one.text} in place of ${one.now} for ${bot.name}`,
          bot: bot.name,
        },
      );
    }
  }
  return next;
}
