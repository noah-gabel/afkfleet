// The one watcher of the bots' live facts (Plan.md P18.7; ADR-0063, F6; docs/ui-contract.md, "A
// bot's live facts"). Components say what they want (`stores.facts.want`, through `useLiveFacts`), and
// it keeps the session's one watch at the union of it. What came of it is in `stores.facts`, which
// the live layer (live.ts) tells the events.
//
// - **When it sends:** when the union changes, every `RENEW_EVERY_MS` while anything is wanted, and
//   after each refetch of the live events (`ready`, `resync`), whose answer is the state again. When
//   nothing is wanted any more it sends an empty watch, once. What changes in one turn is one
//   change: a component that remounts sends nothing.
// - **One request at a time.** What changes during one goes out after its answer.
// - **404:** a bot it named is gone, and the answer doesn't say which. It reads every bot and sends the
//   watch without the missing ones. **403:** the person doesn't manage the bot whose place it asked:
//   it sends the watch without that place. Either is named again only once the server says the bot
//   is there, or managed (`stores.facts.seen`), and at the next renewal then: so a server that
//   contradicts itself is never asked in a loop.
// - **A 404 with every bot there** is a server's that is older than live facts: it answers so on any
//   path it doesn't know. The page says that nothing comes of those bots, and the renewals go on, for
//   the day it's updated. Every bot is read again only when the watch names another one, or after a
//   screen's read of the bots or a refetch, which may have said something new.
// - **429:** what's shown stays, and nothing is sent before the next renewal, or before the wait the
//   server asked for where that's longer, whatever changes meanwhile. After any other failure the
//   next renewal tries again. While they go on being refused the watch the server has runs out, and
//   the page says that it shows the last known state (liveFacts.ts, `isLastKnown`).
// - **While the banner is up it sends nothing** (watched.ts raises it, for `unreachable` and its like):
//   the shell checks the server, and the watch goes on when the banner goes down.
// - **A session of its own:** a sign-out, a sign-in and the session's end drop everything the page
//   knows, and the answer to an earlier session's request changes nothing.
import type { ApiClient } from "../api/ApiClient";
import { toApiError } from "../api/ApiError";
import { allowed, sameWatch, unionOf } from "../api/factsWants";
import { readEveryBot } from "../api/queries";
import type { CommandError } from "../generated/CommandError";
import type { WatchRequest } from "../generated/WatchRequest";
import type { AppStores } from "./stores";

/** How often a watch is sent again while anything is wanted: its lease is 30 seconds at most. */
export const RENEW_EVERY_MS = 10_000;

/** The facts watcher of one App; see the module comment. */
export interface FactsWatcher {
  /** Watches what's wanted until the answer is called. */
  attach(): () => void;
}

/** A session's watch as the server has it, and when to send the next. */
interface Watching {
  /** A request, or the bots' read after its 404, is under way. */
  busy: boolean;
  /** The watch is to be sent as soon as it may be, changed or not. */
  due: boolean;
  /**
   * The last union sent, before what can't be asked was left out of it; null before the first, and
   * once something of it was dropped.
   */
  wished: WatchRequest | null;
  /** The server may hold a watch: one was sent, and no empty one after it. */
  held: boolean;
  /** The 404 after which every bot was read and none was missing; null once a watch was granted. */
  there: AllThere | null;
  /** The next renewal. */
  renewal: ReturnType<typeof setTimeout> | undefined;
  /** The wait after a 429: nothing is sent before its end. */
  limit: ReturnType<typeof setTimeout> | undefined;
}

/** What a 404's read of the bots found, and what was read before it. */
interface AllThere {
  /** The bots the refused watch named, every one there. */
  readonly bots: ReadonlySet<string>;
  /** `reads` and `refetches` of `stores.facts` when they were read. */
  readonly reads: number;
  readonly refetches: number;
}

/** The facts watcher over the app's (validated, watched) client. */
export function createFactsWatcher(apiClient: ApiClient, stores: AppStores): FactsWatcher {
  const { facts, session, connection } = stores;
  /** The watch of the current sign-in while attached; a new one starts over. */
  let current: Watching | null = null;
  /** The generation `current` belongs to. */
  let generation = session.getState().generation;
  let looking = false;

  /** Looks at what's to be sent, once for everything that changes in this turn. */
  function look(): void {
    if (looking) {
      return;
    }
    looking = true;
    queueMicrotask(() => {
      looking = false;
      if (current !== null) {
        next(current);
      }
    });
  }

  /** Drops what's no longer wanted, and sends the watch if it's to be sent now. */
  function next(watching: Watching): void {
    const wished = unionOf([...facts.getState().wants.values()]);
    const { book } = facts.getState();
    facts.getState().narrow(wished);
    if (facts.getState().book !== book) {
      // What's dropped comes only with a new watch, also when it's wanted again before the next.
      watching.wished = null;
    }
    if (
      watching.busy ||
      watching.limit !== undefined ||
      session.getState().phase !== "signed_in" ||
      connection.getState().status !== "ok"
    ) {
      return;
    }
    const request = allowed(wished, facts.getState().blocks);
    const changed = watching.wished === null || !sameWatch(wished, watching.wished);
    if ((watching.due || changed) && (request.bots.length > 0 || watching.held)) {
      void send(watching, wished, request);
      return;
    }
    watching.due = false;
    watching.wished = wished;
    renew(watching);
  }

  /** Sends `request`, what may be asked of `wished`, and takes what comes of it. */
  async function send(
    watching: Watching,
    wished: WatchRequest,
    request: WatchRequest,
  ): Promise<void> {
    clearTimeout(watching.renewal);
    watching.renewal = undefined;
    watching.busy = true;
    watching.due = false;
    watching.wished = wished;
    watching.held = request.bots.length > 0;
    facts.getState().asked(request, Date.now());
    try {
      const answer = await apiClient.watchFacts(request);
      if (watching === current) {
        watching.there = null;
        facts.getState().answered(answer, Date.now());
      }
    } catch (rejection) {
      if (watching === current) {
        facts.getState().unanswered();
        await refused(watching, request, toApiError(rejection).error);
      }
    }
    watching.busy = false;
    if (watching === current) {
      renew(watching);
      look();
    }
  }

  /** What a refusal of `request` asks for; anything else waits for the next renewal. */
  async function refused(
    watching: Watching,
    request: WatchRequest,
    error: CommandError,
  ): Promise<void> {
    switch (error.api?.status) {
      case 403: {
        const asked = request.bots.find(({ parts }) => parts.includes("place"));
        if (asked !== undefined) {
          facts.getState().placeRefused(asked.bot_id);
          watching.due = true;
        }
        return;
      }
      case 404:
        return notFound(
          watching,
          request.bots.map(({ bot_id }) => bot_id),
        );
      case 429: {
        const asked = (error.api.retry_after_secs ?? 0) * 1000;
        watching.limit = setTimeout(
          () => {
            watching.limit = undefined;
            watching.due = true;
            look();
          },
          Math.max(RENEW_EVERY_MS, asked),
        );
        return;
      }
      default:
        return;
    }
  }

  /** A 404 of a watch that named `named`: which of them are gone, or that the server knows no watch. */
  async function notFound(watching: Watching, named: readonly string[]): Promise<void> {
    const { reads, refetches } = facts.getState();
    const { there } = watching;
    if (named.length === 0) {
      return;
    }
    if (
      there?.reads !== reads ||
      there.refetches !== refetches ||
      !named.every((id) => there.bots.has(id))
    ) {
      const bots = await readEveryBot(apiClient).catch(() => null);
      if (bots === null || watching !== current) {
        return;
      }
      facts.getState().seen(bots);
      const listed = new Set(bots.map((bot) => bot.id));
      const gone = named.filter((id) => !listed.has(id));
      if (gone.length > 0) {
        for (const id of gone) {
          facts.getState().removed(id);
        }
        watching.due = true;
        return;
      }
      watching.there = { bots: new Set(named), reads, refetches };
    }
    facts.getState().notServed();
  }

  /** Sends the watch again in `RENEW_EVERY_MS`, while anything is wanted. */
  function renew(watching: Watching): void {
    if (watching.renewal !== undefined || facts.getState().wants.size === 0) {
      return;
    }
    watching.renewal = setTimeout(() => {
      watching.renewal = undefined;
      watching.due = true;
      look();
    }, RENEW_EVERY_MS);
  }

  /** Ends `current`: no timer of it runs on, and its request's answer changes nothing. */
  function stop(): void {
    clearTimeout(current?.renewal);
    clearTimeout(current?.limit);
    current = null;
  }

  /** Follows the session: a new sign-in starts over, and its end drops what's known. */
  function followed(): void {
    const { phase, generation: now } = session.getState();
    if (phase === "signed_out" || now !== generation) {
      generation = now;
      stop();
      facts.getState().clear();
    }
    if (current === null && phase === "signed_in") {
      current = fresh();
    }
    look();
  }

  return {
    attach() {
      const unsubscribes = [
        session.subscribe(followed),
        facts.subscribe((state, before) => {
          if (state.refetches !== before.refetches && current !== null) {
            current.due = true;
          }
          if (state.refetches !== before.refetches || state.wants !== before.wants) {
            look();
          }
        }),
        connection.subscribe((state, before) => {
          if (state.status === "ok" && before.status !== "ok" && current !== null) {
            current.due = true;
            look();
          }
        }),
      ];
      followed();
      return () => {
        for (const unsubscribe of unsubscribes) {
          unsubscribe();
        }
        stop();
      };
    },
  };
}

/** A session nothing was sent in yet. */
function fresh(): Watching {
  return {
    busy: false,
    due: false,
    wished: null,
    held: false,
    there: null,
    renewal: undefined,
    limit: undefined,
  };
}
