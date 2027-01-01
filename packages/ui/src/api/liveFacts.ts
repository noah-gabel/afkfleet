// A bot's live facts as the page knows them (Plan.md P18.7; ADR-0063, F4, F6): the rules of
// docs/ui-contract.md, "A bot's live facts", word for word. Pure: the facts watcher
// (app/factsWatcher.ts) says what was asked and answered, the live layer (app/live.ts) what the
// events told, and one store an App (`stores.facts`) keeps the book, in memory only: it holds where
// a bot stands.
//
// - **First the answer, then the frames.** A watch's answer is the state. A frame counts at once,
//   and one that came after the request was sent goes on top of its answer, in order.
// - **`vitals`, `place`, `held` and each slot are one value each,** replaced whole. What a frame
//   doesn't name didn't change; what an answer leaves out isn't known.
// - **`forgotten` first, then the frame's values.** A forgotten part is gone, with what its slots
//   last showed.
// - **A frame counts only for a bot and a part the latest request names.** What a page stopped
//   watching is dropped, and a `bot_removed` ends the bot's facts until a watch names it again.
// - **A slot that stops being known keeps what it last held,** its item or nothing, and since when it
//   isn't known. So it never reads as empty for that; a slot the page never knew isn't in the book.
// - **What isn't known is null or left out,** never a number.
// - **A watch is a lease.** `expires_in` seconds after the last granted one was sent the server sends
//   nothing more, not even a `forgotten`: what's known stays, and is only the last known state
//   (`isLastKnown`) until the next answer.
import type { BotFacts } from "../generated/BotFacts";
import type { BotFactsSlot } from "../generated/BotFactsSlot";
import type { BotPlace } from "../generated/BotPlace";
import type { BotScreenItem } from "../generated/BotScreenItem";
import type { BotVitals } from "../generated/BotVitals";
import type { FactsPart } from "../generated/FactsPart";
import type { WatchRequest } from "../generated/WatchRequest";
import type { WatchResponse } from "../generated/WatchResponse";
import type { WatchStatus } from "../generated/WatchStatus";

/** The bot's own slots: 5 to 8 the armor, 9 to 35 the main rows, 36 to 44 the hotbar, 45 the offhand. */
export const FIRST_SLOT = 5;
export const LAST_SLOT = 45;
/** The hotbar's first slot: the item in its hand is in slot `HOTBAR + held`. */
export const HOTBAR = 36;

/** How long a slot isn't known before it's shown faded, in milliseconds. */
export const FADE_AFTER_MS = 10_000;

/** An item in a slot, and the uses it has when new, for one that wears. */
export interface SlotItem {
  readonly item: BotScreenItem;
  readonly maxDurability?: number;
}

/** A slot the page knows, or knew: one it never knew has none. */
export interface SlotFacts {
  /** What it held when that was last known; null for nothing. */
  readonly last: SlotItem | null;
  /** Since when what it holds isn't known, in ms since the epoch; null while it is. */
  readonly unknownSince: number | null;
}

/** What the page knows of one bot. */
export interface KnownFacts {
  /**
   * What became of it in the last answer; null before one. `not_served` is the page's own word: the
   * server refuses the watch as if the bot were gone, though it has the bot.
   */
  readonly status: WatchStatus | "not_served" | null;
  readonly vitals: BotVitals | null;
  readonly place: BotPlace | null;
  /** The hotbar slot in its hand, 0 to 8. */
  readonly held: number | null;
  readonly slots: ReadonlyMap<number, SlotFacts>;
  /**
   * Until when the last granted watch that names it sends its facts, in ms since the epoch; null
   * before one.
   */
  readonly leaseEnds: number | null;
}

/** A `bot_facts` frame, and when it came. */
interface Frame {
  readonly botId: string;
  readonly facts: BotFacts;
  readonly at: number;
}

/** What the page knows of every bot it watches; see the module comment. */
export interface FactsBook {
  /** The latest request: each bot it names, with its parts. */
  readonly named: ReadonlyMap<string, ReadonlySet<FactsPart>>;
  /** What's known of each of them; one nothing was told of has none. */
  readonly bots: ReadonlyMap<string, KnownFacts>;
  /** A request on its way: when it was sent, what was known then, and the frames since; else null. */
  readonly sent: {
    readonly at: number;
    readonly known: ReadonlyMap<string, KnownFacts>;
    readonly frames: readonly Frame[];
  } | null;
}

/** Nothing known: a bot no answer and no frame told of. */
export const NOTHING_KNOWN: KnownFacts = {
  status: null,
  vitals: null,
  place: null,
  held: null,
  slots: new Map(),
  leaseEnds: null,
};

/** Nothing watched. */
export const EMPTY_BOOK: FactsBook = { named: new Map(), bots: new Map(), sent: null };

/**
 * `request` is on its way since `now`: it's what's watched from now, and the frames from now go on
 * its answer.
 */
export function asked(book: FactsBook, request: WatchRequest, now: number): FactsBook {
  const named = new Map(request.bots.map(({ bot_id, parts }) => [bot_id, new Set(parts)]));
  const known = kept(book.bots, named);
  return { named, bots: known, sent: { at: now, known, frames: [] } };
}

/** The latest request's answer came at `now`: it's the state, and the frames since go on top. */
export function answered(book: FactsBook, answer: WatchResponse, now: number): FactsBook {
  const before = book.sent?.known ?? book.bots;
  // The server counts from when the request came, which is no earlier than this.
  const leaseEnds = (book.sent?.at ?? now) + answer.expires_in * 1000;
  const bots = new Map<string, KnownFacts>();
  for (const { bot_id, status, facts } of answer.bots) {
    const parts = book.named.get(bot_id);
    if (parts !== undefined) {
      const known = stateOf(before.get(bot_id) ?? NOTHING_KNOWN, status, facts, parts, now);
      bots.set(bot_id, { ...known, leaseEnds });
    }
  }
  for (const { botId, facts, at } of book.sent?.frames ?? []) {
    const parts = book.named.get(botId);
    if (parts !== undefined) {
      bots.set(botId, changed(bots.get(botId) ?? NOTHING_KNOWN, facts, parts, at));
    }
  }
  return { named: book.named, bots, sent: null };
}

/**
 * The latest request was refused, or got no answer: what's known stays, for as long as the last
 * granted watch runs. What only frames told has no such watch: the answer before them was lost, and
 * it's the last known state from now.
 */
export function unanswered(book: FactsBook): FactsBook {
  const bots = new Map<string, KnownFacts>();
  for (const [botId, known] of book.bots) {
    const leaseEnds = known.leaseEnds ?? book.sent?.at ?? null;
    bots.set(botId, known.status === null ? { ...known, leaseEnds } : known);
  }
  return { named: book.named, bots, sent: null };
}

/**
 * The server refused the latest request as if a bot were gone, but it has every bot of it: one
 * older than live facts, which knows no such request. Nothing comes of its bots, then, but one a
 * watch was granted for keeps what's known.
 */
export function notServed(book: FactsBook): FactsBook {
  const bots = new Map(book.bots);
  for (const botId of book.named.keys()) {
    const known = bots.get(botId) ?? NOTHING_KNOWN;
    if (known.leaseEnds === null) {
      bots.set(botId, { ...known, status: "not_served" });
    }
  }
  return { ...book, bots };
}

/** A `bot_facts` frame of `botId` came at `now`. */
export function told(book: FactsBook, botId: string, facts: BotFacts, now: number): FactsBook {
  const parts = book.named.get(botId);
  if (parts === undefined) {
    return book;
  }
  const bots = new Map(book.bots);
  bots.set(botId, changed(bots.get(botId) ?? NOTHING_KNOWN, facts, parts, now));
  const sent =
    book.sent === null
      ? null
      : { ...book.sent, frames: [...book.sent.frames, { botId, facts, at: now }] };
  return { named: book.named, bots, sent };
}

/** `botId` is gone for the person: nothing of it stays, nor counts until a watch names it again. */
export function removed(book: FactsBook, botId: string): FactsBook {
  const named = new Map(book.named);
  return named.delete(botId) ? under(book, named) : book;
}

/**
 * Only what `watch` names is wanted still: the rest is dropped now, before the next request says
 * so. What `watch` names beyond the latest request waits for its own request.
 */
export function narrowed(book: FactsBook, watch: WatchRequest): FactsBook {
  const wanted = new Map(watch.bots.map(({ bot_id, parts }) => [bot_id, new Set(parts)]));
  const named = new Map<string, ReadonlySet<FactsPart>>();
  let same = true;
  for (const [botId, parts] of book.named) {
    const left = new Set([...parts].filter((part) => wanted.get(botId)?.has(part)));
    same &&= left.size === parts.size;
    if (left.size > 0) {
      named.set(botId, left);
    }
  }
  return same ? book : under(book, named);
}

/** Whether `slot` is shown faded at `now`: what it holds isn't known for more than 10 seconds. */
export function isFaded(slot: SlotFacts, now: number): boolean {
  return slot.unknownSince !== null && now - slot.unknownSince > FADE_AFTER_MS;
}

/** Whether `known` is only the last known state at `now`: the watch that told it has run out. */
export function isLastKnown(known: KnownFacts, now: number): boolean {
  return known.leaseEnds !== null && now >= known.leaseEnds;
}

/** `book` with only what `named` names. */
function under(book: FactsBook, named: FactsBook["named"]): FactsBook {
  const sent = book.sent === null ? null : { ...book.sent, known: kept(book.sent.known, named) };
  return { named, bots: kept(book.bots, named), sent };
}

/** Of `bots`, the ones `named` names, each with the parts it names. */
function kept(
  bots: ReadonlyMap<string, KnownFacts>,
  named: FactsBook["named"],
): ReadonlyMap<string, KnownFacts> {
  const left = new Map<string, KnownFacts>();
  for (const [botId, parts] of named) {
    const known = bots.get(botId);
    if (known !== undefined) {
      left.set(
        botId,
        without(known, (part) => !parts.has(part)),
      );
    }
  }
  return left;
}

/** `known` without the parts `gone` says. */
function without(known: KnownFacts, gone: (part: FactsPart) => boolean): KnownFacts {
  return {
    status: known.status,
    vitals: gone("vitals") ? null : known.vitals,
    place: gone("place") ? null : known.place,
    held: gone("inventory") ? null : known.held,
    slots: gone("inventory") ? NOTHING_KNOWN.slots : known.slots,
    leaseEnds: known.leaseEnds,
  };
}

/** An answer's `facts` as the state; `before` only says what an unknown slot last held. */
function stateOf(
  before: KnownFacts,
  status: WatchStatus,
  facts: BotFacts,
  parts: ReadonlySet<FactsPart>,
  now: number,
): KnownFacts {
  // An answer that knows the inventory names every slot. One it doesn't name isn't known, like
  // one it says so of.
  const slots = new Map<number, SlotFacts>();
  if (facts.slots !== undefined) {
    for (const [slot, was] of before.slots) {
      slots.set(slot, unknown(was, now));
    }
  }
  return changed({ ...NOTHING_KNOWN, status, slots }, facts, parts, now);
}

/** `known` with a frame's `facts`: what it forgets first, then its values, of `parts` alone. */
function changed(
  known: KnownFacts,
  facts: BotFacts,
  parts: ReadonlySet<FactsPart>,
  now: number,
): KnownFacts {
  const forgotten = new Set(facts.forgotten);
  const left = without(known, (part) => forgotten.has(part));
  const inventory = parts.has("inventory");
  return {
    status: left.status,
    vitals: (parts.has("vitals") ? facts.vitals : undefined) ?? left.vitals,
    place: (parts.has("place") ? facts.place : undefined) ?? left.place,
    held: (inventory ? facts.held : undefined) ?? left.held,
    slots:
      inventory && facts.slots !== undefined
        ? changedSlots(left.slots, facts.slots, now)
        : left.slots,
    leaseEnds: left.leaseEnds,
  };
}

/** `slots` with each of `told` replaced whole; one that isn't known keeps what it last held. */
function changedSlots(
  slots: ReadonlyMap<number, SlotFacts>,
  told: readonly BotFactsSlot[],
  now: number,
): ReadonlyMap<number, SlotFacts> {
  const next = new Map(slots);
  for (const { slot, item, max_durability, unknown: isUnknown } of told) {
    if (slot < FIRST_SLOT || slot > LAST_SLOT) {
      continue;
    }
    if (isUnknown === true) {
      const was = next.get(slot);
      if (was !== undefined) {
        next.set(slot, unknown(was, now));
      }
      continue;
    }
    next.set(slot, { last: held(item, max_durability), unknownSince: null });
  }
  return next;
}

/** A slot's item with the uses it has when new; null for an empty slot. */
function held(item: BotScreenItem | undefined, maxDurability: number | undefined): SlotItem | null {
  if (item === undefined) {
    return null;
  }
  return maxDurability === undefined ? { item } : { item, maxDurability };
}

/** `slot`, not known at `now`: it counts from when that was first so. */
function unknown(slot: SlotFacts, now: number): SlotFacts {
  return { last: slot.last, unknownSince: Math.min(slot.unknownSince ?? now, now) };
}
