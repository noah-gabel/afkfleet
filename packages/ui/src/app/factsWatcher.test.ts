import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ApiClient } from "../api/ApiClient";
import { FakeApiClient, fakeApiError } from "../api/FakeApiClient";
import { EMPTY_BOOK, isLastKnown, NOTHING_KNOWN } from "../api/liveFacts";
import type { BotFacts } from "../generated/BotFacts";
import type { FactsPart } from "../generated/FactsPart";
import type { WatchRequest } from "../generated/WatchRequest";
import type { WatchResponse } from "../generated/WatchResponse";
import { account } from "../test/accounts";
import { answerOf, PLACE, watchOf } from "../test/facts";
import { deferred } from "../test/fixtures";
import { bot, botId } from "../test/live";
import { refusal } from "../test/signIn";
import { createFactsWatcher, RENEW_EVERY_MS } from "./factsWatcher";
import { createAppStores } from "./stores";
import { watched } from "./watched";

const ONE = botId(1);
const TWO = botId(2);
const FACTS: BotFacts = { vitals: { health: 20, max_health: 20, food: 18 } };

/** What a test attached, undone after it. */
const undo: (() => void)[] = [];

beforeEach(() => {
  vi.useFakeTimers({
    toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date"],
  });
});

afterEach(() => {
  for (const step of undo.splice(0)) {
    step();
  }
  vi.useRealTimers();
});

/** Every bot `request` names, watched, with `FACTS`. */
function granted(request: WatchRequest): WatchResponse {
  return answerOf(...request.bots.map(({ bot_id }) => [bot_id, FACTS] as const));
}

/** A watcher over a fake with `handlers`, attached, signed in. */
function setup(handlers: Partial<ApiClient> = {}) {
  const fake = new FakeApiClient({ watchFacts: async (request) => granted(request), ...handlers });
  const stores = createAppStores();
  const client = watched(fake, stores, { sessionEnded() {}, recovered() {} });
  const watcher = createFactsWatcher(client, stores);
  undo.push(watcher.attach());
  stores.session.getState().signIn();
  return {
    fake,
    stores,
    watcher,
    want: (id: string, ...parts: FactsPart[]) => stores.facts.getState().want({ botId: id, parts }),
    /** Every watch sent so far, in order. */
    sent: () =>
      fake.calls
        .filter((call) => call.method === "watchFacts")
        .map((call) => call.args[0] as WatchRequest),
    known: (id = ONE) => stores.facts.getState().book.bots.get(id),
  };
}

/** A `watchFacts` whose every request waits for the test, in order. */
function held() {
  const requests: WatchRequest[] = [];
  const answers: ReturnType<typeof deferred<WatchResponse>>[] = [];
  return {
    requests,
    watchFacts: (request: WatchRequest) => {
      const answer = deferred<WatchResponse>();
      requests.push(request);
      answers.push(answer);
      return answer.promise;
    },
    /** Grants request `n`, with `facts` for each bot. */
    async grant(n: number, facts: BotFacts = FACTS) {
      const request = requests[n] ?? watchOf();
      answers[n]?.resolve(answerOf(...request.bots.map(({ bot_id }) => [bot_id, facts] as const)));
      await settle();
    },
    async refuse(n: number, error: unknown) {
      answers[n]?.reject(error);
      await settle();
    },
  };
}

/** Lets the promises that are due run, without moving time. */
async function settle(): Promise<void> {
  await vi.advanceTimersByTimeAsync(0);
}

/** Moves time on by `ms`. */
async function later(ms: number): Promise<void> {
  await vi.advanceTimersByTimeAsync(ms);
}

describe("what's sent", () => {
  it("is nothing while nothing is wanted, or nobody is signed in", async () => {
    const { stores, sent, want } = setup();
    await later(RENEW_EVERY_MS * 3);

    stores.session.getState().signOut();
    want(ONE, "vitals");
    await later(RENEW_EVERY_MS * 3);

    expect(sent()).toEqual([]);
  });

  it("is one watch of all that's wanted, sent once for what came in one turn", async () => {
    const { sent, want, known } = setup();

    want(ONE, "vitals");
    want(TWO, "vitals");
    want(ONE, "inventory");
    await settle();

    expect(sent()).toEqual([watchOf([ONE, ["vitals", "inventory"]], [TWO, ["vitals"]])]);
    expect(known()).toMatchObject({ status: "watching", vitals: FACTS.vitals });
  });

  it("is sent again when the union changes, and not for a want it holds already", async () => {
    const { sent, want } = setup();
    want(ONE, "vitals", "inventory");
    await settle();

    const release = want(ONE, "vitals");
    await settle();
    release();
    await settle();
    expect(sent()).toHaveLength(1);

    want(ONE, "place");
    await settle();
    expect(sent()).toHaveLength(2);
    expect(sent()[1]).toEqual(watchOf([ONE, ["vitals", "place", "inventory"]]));
  });

  it("is sent every 10 seconds while anything is wanted", async () => {
    const { sent, want } = setup();
    want(ONE, "vitals");
    await settle();

    await later(RENEW_EVERY_MS - 1);
    expect(sent()).toHaveLength(1);
    await later(1);
    expect(sent()).toHaveLength(2);
    await later(RENEW_EVERY_MS * 2);

    expect(RENEW_EVERY_MS).toBe(10_000);
    expect(sent()).toEqual(Array.from({ length: 4 }, () => watchOf([ONE, ["vitals"]])));
  });

  it("is an empty watch, once, when nothing is wanted any more, and then nothing", async () => {
    const { stores, sent, want, known } = setup();
    const release = want(ONE, "vitals");
    await settle();

    release();
    await settle();
    stores.facts.getState().refetched();
    await later(RENEW_EVERY_MS * 3);

    expect(sent()).toEqual([watchOf([ONE, ["vitals"]]), { bots: [] }]);
    expect(known()).toBeUndefined();
  });

  it("isn't changed by a component that goes and comes back in the same turn", async () => {
    const { sent, want, known } = setup();
    const release = want(ONE, "vitals");
    await settle();

    release();
    want(ONE, "vitals");
    await settle();

    expect(sent()).toHaveLength(1);
    expect(known()?.vitals).toEqual(FACTS.vitals);
  });

  it("is dropped with what's no longer wanted, before the next answer comes", async () => {
    const requests = held();
    const { want, known } = setup({ watchFacts: requests.watchFacts });
    want(ONE, "vitals");
    const release = want(ONE, "place");
    await settle();
    await requests.grant(0, { ...FACTS, place: PLACE });
    expect(known()?.place).toEqual(PLACE);

    release();
    await settle();

    expect(known()).toMatchObject({ place: null, vitals: FACTS.vitals });
  });
});

describe("a refetch of the live events", () => {
  it("sends the watch again at once, and its answer is the state", async () => {
    const answers: BotFacts[] = [FACTS, { vitals: { food: 2 } }];
    const { stores, sent, want, known } = setup({
      watchFacts: async () => answerOf([ONE, answers.shift() ?? FACTS]),
    });
    want(ONE, "vitals");
    await settle();

    stores.facts.getState().refetched();
    await settle();

    expect(sent()).toHaveLength(2);
    expect(known()?.vitals).toEqual({ food: 2 });
    // The next renewal counts from this one.
    await later(RENEW_EVERY_MS - 1);
    expect(sent()).toHaveLength(2);
  });

  it("during a request sends it again after its answer", async () => {
    const requests = held();
    const { stores, want } = setup({ watchFacts: requests.watchFacts });
    want(ONE, "vitals");
    await settle();

    stores.facts.getState().refetched();
    stores.facts.getState().refetched();
    await settle();
    expect(requests.requests).toHaveLength(1);
    await requests.grant(0);

    expect(requests.requests).toHaveLength(2);
    await requests.grant(1);
    expect(requests.requests).toHaveLength(2);
  });
});

describe("one request at a time", () => {
  it("keeps a changed union until the answer before it came", async () => {
    const requests = held();
    const { want } = setup({ watchFacts: requests.watchFacts });
    want(ONE, "vitals");
    await settle();

    want(TWO, "vitals");
    await later(RENEW_EVERY_MS * 2);
    expect(requests.requests).toEqual([watchOf([ONE, ["vitals"]])]);
    await requests.grant(0);

    expect(requests.requests).toEqual([
      watchOf([ONE, ["vitals"]]),
      watchOf([ONE, ["vitals"]], [TWO, ["vitals"]]),
    ]);
  });
});

describe("a component that goes and comes back while a request is out", () => {
  it("gets its facts right after that request's answer, which no longer counted for it", async () => {
    const requests = held();
    const { want, known } = setup({ watchFacts: requests.watchFacts });
    const release = want(ONE, "vitals");
    await settle();

    release();
    await settle();
    want(ONE, "vitals");
    await settle();
    await requests.grant(0);
    expect(requests.requests).toHaveLength(2);
    await requests.grant(1);

    expect(known()?.vitals).toEqual(FACTS.vitals);
    expect(requests.requests).toHaveLength(2);
  });
});

describe("a 404", () => {
  /** Refuses every watch that names a bot `gone` holds. */
  const without = (gone: Set<string>) => async (request: WatchRequest) => {
    if (request.bots.some(({ bot_id }) => gone.has(bot_id))) {
      throw refusal(404, "not_found");
    }
    return granted(request);
  };

  it("reads the bots again, every page, and sends the watch without the gone ones", async () => {
    const { fake, sent, want, known } = setup({
      watchFacts: without(new Set([ONE])),
      bots: async (before) =>
        before === undefined ? { items: [bot(3)], next: botId(3) } : { items: [bot(2)] },
    });
    want(ONE, "vitals");
    want(TWO, "vitals");

    await settle();

    expect(sent()).toEqual([
      watchOf([ONE, ["vitals"]], [TWO, ["vitals"]]),
      watchOf([TWO, ["vitals"]]),
    ]);
    expect(fake.calls.filter((call) => call.method === "bots")).toHaveLength(2);
    expect([known(ONE), known(TWO)?.vitals]).toEqual([undefined, FACTS.vitals]);
    // It's named no more, until the server says the bot is there again.
    await later(RENEW_EVERY_MS);
    expect(sent()[2]).toEqual(watchOf([TWO, ["vitals"]]));
  });

  it("names a gone bot again, at the next renewal, once the server says it's there", async () => {
    const gone = new Set([ONE]);
    const { stores, sent, want } = setup({
      watchFacts: without(gone),
      bots: async () => ({ items: [bot(2)] }),
    });
    want(ONE, "vitals");
    want(TWO, "vitals");
    await settle();

    gone.clear();
    stores.facts.getState().seen([bot(1)]);
    await later(RENEW_EVERY_MS);

    expect(sent()[2]).toEqual(watchOf([ONE, ["vitals"]], [TWO, ["vitals"]]));
  });

  it("takes the bots it read as the server's word: one gone before is back", async () => {
    const gone = new Set([TWO]);
    const { stores, sent, want } = setup({
      watchFacts: without(gone),
      bots: async () => ({ items: [bot(1)] }),
    });
    stores.facts.getState().removed(ONE);
    want(ONE, "vitals");
    want(TWO, "vitals");

    await settle();

    expect(sent()).toEqual([watchOf([TWO, ["vitals"]]), watchOf([ONE, ["vitals"]])]);
  });

  it("with every bot still there waits for the next renewal", async () => {
    const { sent, want } = setup({
      watchFacts: async () => {
        throw refusal(404, "not_found");
      },
      bots: async () => ({ items: [bot(1)] }),
    });
    want(ONE, "vitals");

    await later(RENEW_EVERY_MS - 1);
    expect(sent()).toHaveLength(1);
    await later(1);

    expect(sent()).toHaveLength(2);
  });

  it("whose bots can't be read waits for the next renewal, naming them all", async () => {
    const { sent, want } = setup({
      watchFacts: without(new Set([ONE])),
      bots: async () => {
        throw refusal(500, "internal");
      },
    });
    want(ONE, "vitals");
    want(TWO, "vitals");

    await later(RENEW_EVERY_MS);

    expect(sent()).toHaveLength(2);
    expect(sent()[1]).toEqual(sent()[0]);
  });

  it("asks nothing else while the bots are read", async () => {
    const list = deferred<{ items: ReturnType<typeof bot>[] }>();
    const { sent, want } = setup({
      watchFacts: without(new Set([ONE])),
      bots: () => list.promise,
    });
    want(ONE, "vitals");
    await settle();

    want(TWO, "vitals");
    await later(RENEW_EVERY_MS * 2);
    expect(sent()).toHaveLength(1);
    list.resolve({ items: [bot(2)] });
    await settle();

    expect(sent()[1]).toEqual(watchOf([TWO, ["vitals"]]));
  });
});

describe("a server that knows no watch, and answers every one with 404", () => {
  /** A watcher beside it: it has bots 1 and 2. `knows` makes it one that knows the watch. */
  function older() {
    let serves: ApiClient["watchFacts"] | null = null;
    const watcher = setup({
      watchFacts: async (request) => {
        if (serves !== null) {
          return serves(request);
        }
        throw refusal(404, "not_found");
      },
      bots: async () => ({ items: [bot(2), bot(1)] }),
    });
    return {
      ...watcher,
      knows: (watchFacts: ApiClient["watchFacts"] = async (request) => granted(request)) => {
        serves = watchFacts;
      },
      /** How often the bots' list was read. */
      listed: () => watcher.fake.calls.filter((call) => call.method === "bots").length,
    };
  }

  it("has its bots read once, however often the same watch is refused", async () => {
    const { sent, want, listed, known } = older();
    want(ONE, "vitals");

    await later(RENEW_EVERY_MS * 6);

    expect(sent()).toHaveLength(7);
    expect(listed()).toBe(1);
    expect(known()).toEqual({ ...NOTHING_KNOWN, status: "not_served" });
  });

  it("has them read again when the watch names another bot, and not when it names fewer", async () => {
    const { want, listed, known } = older();
    const release = want(ONE, "vitals");
    await settle();

    want(TWO, "vitals");
    await later(RENEW_EVERY_MS * 2);
    expect(listed()).toBe(2);
    expect(known(TWO)?.status).toBe("not_served");

    release();
    await later(RENEW_EVERY_MS * 2);
    expect(listed()).toBe(2);
  });

  it.each([
    [
      "a screen read the bots",
      (stores: ReturnType<typeof createAppStores>) => stores.facts.getState().read([bot(1)]),
    ],
    [
      "the live events were read from the start",
      (stores: ReturnType<typeof createAppStores>) => stores.facts.getState().refetched(),
    ],
  ])("has them read once more after %s", async (_, news) => {
    const { stores, want, listed } = older();
    want(ONE, "vitals");
    await later(RENEW_EVERY_MS);
    expect(listed()).toBe(1);

    news(stores);
    await later(RENEW_EVERY_MS * 3);

    expect(listed()).toBe(2);
  });

  it("isn't asked for its bots because a watch was ended", async () => {
    const { stores, sent, want, listed } = older();
    const release = want(ONE, "vitals");
    await settle();
    stores.facts.getState().read([bot(1)]);

    release();
    await later(RENEW_EVERY_MS * 2);

    expect(sent()).toEqual([watchOf([ONE, ["vitals"]]), { bots: [] }]);
    expect(listed()).toBe(1);
  });

  it("says so at once when its bot's page is opened again, without a read", async () => {
    const { want, listed, known } = older();
    const release = want(ONE, "vitals");
    await settle();
    release();
    await settle();
    expect(known()).toBeUndefined();

    want(ONE, "vitals");
    await settle();

    expect(known()?.status).toBe("not_served");
    expect(listed()).toBe(1);
  });

  it("is watched from the next renewal once it's updated, and a 404 then reads the bots", async () => {
    const { want, listed, known, knows } = older();
    want(ONE, "vitals");
    await settle();

    knows();
    await later(RENEW_EVERY_MS);
    expect(known()).toMatchObject({ status: "watching", vitals: FACTS.vitals });

    knows(async () => {
      throw refusal(404, "not_found");
    });
    await later(RENEW_EVERY_MS);
    expect(listed()).toBe(2);
    // One was granted before: what's known stays, until that watch has run out.
    expect(known()).toMatchObject({ status: "watching", vitals: FACTS.vitals });
  });
});

describe("a 403", () => {
  /** Refuses the place of every bot. */
  const placeless = async (request: WatchRequest) => {
    if (request.bots.some(({ parts }) => parts.includes("place"))) {
      throw refusal(403, "forbidden");
    }
    return granted(request);
  };

  it("sends the watch without the place at once, and doesn't ask it again", async () => {
    const { sent, want, known } = setup({ watchFacts: placeless });
    want(ONE, "vitals", "place", "inventory");

    await settle();
    await later(RENEW_EVERY_MS);

    expect(sent()).toEqual([
      watchOf([ONE, ["vitals", "place", "inventory"]]),
      watchOf([ONE, ["vitals", "inventory"]]),
      watchOf([ONE, ["vitals", "inventory"]]),
    ]);
    expect(known()?.vitals).toEqual(FACTS.vitals);
  });

  it("asks the place again only once the server says the person manages the bot", async () => {
    let manages = false;
    const { stores, sent, want } = setup({
      watchFacts: (request) => (manages ? Promise.resolve(granted(request)) : placeless(request)),
    });
    want(ONE, "vitals", "place");
    await settle();

    // Another bot managed, and this one at Control: neither says so.
    stores.facts.getState().seen([bot(2), bot(1, { account: account(1, { level: "control" }) })]);
    await later(RENEW_EVERY_MS);
    expect(sent()[2]).toEqual(watchOf([ONE, ["vitals"]]));

    manages = true;
    stores.facts.getState().seen([bot(1, { account: account(1, { level: "manage" }) })]);
    await later(RENEW_EVERY_MS);
    expect(sent()[3]).toEqual(watchOf([ONE, ["vitals", "place"]]));
  });

  it("of a watch without a place waits for the next renewal", async () => {
    const { sent, want } = setup({
      watchFacts: async () => {
        throw refusal(403, "forbidden");
      },
    });
    want(ONE, "vitals");

    await later(RENEW_EVERY_MS - 1);
    expect(sent()).toHaveLength(1);
    await later(1);
    expect(sent()).toHaveLength(2);
  });
});

describe("a 429", () => {
  /** Answers the first watch and then only refuses, asking for `retry_after_secs`. */
  function limited(retry_after_secs?: number) {
    let first = true;
    return setup({
      watchFacts: async (request) => {
        if (first) {
          first = false;
          return granted(request);
        }
        throw refusal(
          429,
          "rate_limited",
          retry_after_secs === undefined ? {} : { retry_after_secs },
        );
      },
    });
  }

  it.each([undefined, 3])(
    "asking for %s seconds waits for the next renewal, and keeps what's shown",
    async (secs) => {
      const { sent, want, known } = limited(secs);
      want(ONE, "vitals");
      await later(RENEW_EVERY_MS);
      expect(sent()).toHaveLength(2);

      await later(RENEW_EVERY_MS - 1);
      expect(sent()).toHaveLength(2);
      expect(known()?.vitals).toEqual(FACTS.vitals);
      await later(1);
      expect(sent()).toHaveLength(3);
    },
  );

  it.each([
    [undefined, RENEW_EVERY_MS],
    [3, RENEW_EVERY_MS],
    [25, 25_000],
  ])(
    "asking for %s seconds is followed after %s ms, whatever changes meanwhile",
    async (secs, wait) => {
      const { stores, sent, want } = limited(secs);
      want(ONE, "vitals");
      await later(RENEW_EVERY_MS);
      expect(sent()).toHaveLength(2);

      want(TWO, "vitals");
      stores.facts.getState().refetched();
      await later(wait - 1);
      expect(sent()).toHaveLength(2);
      await later(1);

      expect(sent()).toHaveLength(3);
      expect(sent()[2]).toEqual(watchOf([ONE, ["vitals"]], [TWO, ["vitals"]]));
    },
  );
});

describe("another failure", () => {
  it("keeps what's shown, and the frames after it, until the next renewal", async () => {
    let fails = false;
    const { stores, sent, want, known } = setup({
      watchFacts: async (request) => {
        if (fails) {
          throw refusal(500, "internal");
        }
        return granted(request);
      },
    });
    want(ONE, "vitals");
    await settle();

    fails = true;
    await later(RENEW_EVERY_MS);
    stores.facts.getState().told(ONE, { vitals: { food: 7 } }, Date.now());
    expect(known()?.vitals).toEqual({ food: 7 });
    fails = false;
    await later(RENEW_EVERY_MS);

    expect(sent()).toHaveLength(3);
    expect(known()?.vitals).toEqual(FACTS.vitals);
  });
});

describe("a watch that runs out", () => {
  it("runs from when its request was sent, however long its answer took", async () => {
    const requests = held();
    const { want, known } = setup({ watchFacts: requests.watchFacts });
    const sentAt = Date.now();
    want(ONE, "vitals");
    await settle();

    await later(4_000);
    await requests.grant(0);

    expect(known()?.leaseEnds).toBe(sentAt + 30_000);
  });

  it.each([429, 500])(
    "while every renewal answers %s leaves the last known state, until one is granted",
    async (status) => {
      let refuses = false;
      const { sent, want, known } = setup({
        watchFacts: async (request) => {
          if (refuses) {
            throw refusal(status, status === 429 ? "rate_limited" : "internal");
          }
          return granted(request);
        },
      });
      const lastKnown = () => isLastKnown(known() ?? NOTHING_KNOWN, Date.now());
      want(ONE, "vitals");
      await later(RENEW_EVERY_MS * 6);
      expect(lastKnown()).toBe(false);

      // The last granted one was sent just now.
      refuses = true;
      await later(29_999);
      expect(lastKnown()).toBe(false);
      await later(1);
      expect(sent()).toHaveLength(7 + 3);
      expect(lastKnown()).toBe(true);
      expect(known()?.vitals).toEqual(FACTS.vitals);

      refuses = false;
      await later(RENEW_EVERY_MS);
      expect(lastKnown()).toBe(false);
    },
  );
});

describe("the banner", () => {
  it("up stops the watch, and the watch goes on at once when it's down again", async () => {
    let down = true;
    const { stores, sent, want } = setup({
      watchFacts: async (request) => {
        if (down) {
          throw fakeApiError("unreachable");
        }
        return granted(request);
      },
      checkServer: async () => {},
    });
    want(ONE, "vitals");
    await settle();
    expect(stores.connection.getState().status).toBe("down");

    await later(RENEW_EVERY_MS * 3);
    want(TWO, "vitals");
    await settle();
    expect(sent()).toHaveLength(1);

    down = false;
    stores.connection.getState().recover(stores.connection.getState().epoch);
    await settle();
    expect(sent()).toHaveLength(2);
    expect(sent()[1]).toEqual(watchOf([ONE, ["vitals"]], [TWO, ["vitals"]]));
  });
});

describe("a removed bot", () => {
  it("is dropped, and named no more until the server says it's there", async () => {
    const { stores, sent, want, known } = setup();
    want(ONE, "vitals");
    want(TWO, "vitals");
    await settle();

    stores.facts.getState().removed(ONE);
    expect(known()).toBeUndefined();
    await later(RENEW_EVERY_MS);
    expect(sent()[1]).toEqual(watchOf([TWO, ["vitals"]]));

    stores.facts.getState().seen([bot(1)]);
    await later(RENEW_EVERY_MS);
    expect(sent()[2]).toEqual(watchOf([ONE, ["vitals"]], [TWO, ["vitals"]]));
  });

  it("that was the only one ends the watch, once", async () => {
    const { stores, sent, want } = setup();
    want(ONE, "vitals");
    await settle();

    stores.facts.getState().removed(ONE);
    await later(RENEW_EVERY_MS * 3);

    expect(sent()).toEqual([watchOf([ONE, ["vitals"]]), { bots: [] }]);
  });
});

describe("the session", () => {
  it.each([
    [
      "a sign-out",
      (stores: ReturnType<typeof createAppStores>) => stores.session.getState().signOut(),
    ],
    [
      "the session's end",
      (stores: ReturnType<typeof createAppStores>) =>
        stores.session.getState().endIfSignedIn(stores.session.getState().generation),
    ],
  ])(
    "%s drops everything at once, a late answer included, and sends nothing more",
    async (_, end) => {
      const requests = held();
      const { stores, want } = setup({ watchFacts: requests.watchFacts });
      want(ONE, "vitals", "place");
      await settle();
      await requests.grant(0, { ...FACTS, place: PLACE });
      stores.facts.getState().placeRefused(ONE);
      stores.facts.getState().refetched();
      await settle();
      expect(requests.requests).toHaveLength(2);

      end(stores);
      const { book, blocks } = stores.facts.getState();
      await requests.grant(1, { ...FACTS, place: PLACE });
      await later(RENEW_EVERY_MS * 3);

      expect(book).toEqual(EMPTY_BOOK);
      expect(blocks.placeless.size).toBe(0);
      expect(stores.facts.getState().book).toEqual(EMPTY_BOOK);
      expect(requests.requests).toHaveLength(2);
    },
  );

  it("of the next sign-in watches what's wanted, without waiting for the last one's request", async () => {
    const requests = held();
    const { stores, want, known } = setup({ watchFacts: requests.watchFacts });
    want(ONE, "vitals");
    await settle();

    stores.session.getState().signOut();
    stores.session.getState().signIn();
    await settle();
    expect(requests.requests).toHaveLength(2);
    await requests.grant(0, { vitals: { food: 1 } });
    expect(known()).toBeUndefined();
    await requests.grant(1, { vitals: { food: 2 } });

    expect(known()?.vitals).toEqual({ food: 2 });
  });

  it("that ends while the bots are read for a 404 marks nothing as gone for the next one", async () => {
    const list = deferred<{ items: ReturnType<typeof bot>[] }>();
    let refuses = true;
    const { fake, stores, sent, want, known } = setup({
      watchFacts: async (request) => {
        if (refuses) {
          throw refusal(404, "not_found");
        }
        return granted(request);
      },
      bots: () => list.promise,
    });
    want(ONE, "vitals");
    await settle();
    expect(fake.calls.filter((call) => call.method === "bots")).toHaveLength(1);

    refuses = false;
    stores.session.getState().signOut();
    stores.session.getState().signIn();
    await settle();
    // The person before didn't have the bot the next one watches.
    list.resolve({ items: [] });
    await settle();
    await later(RENEW_EVERY_MS);

    expect([...stores.facts.getState().blocks.gone]).toEqual([]);
    expect(known()).toMatchObject({ status: "watching", vitals: FACTS.vitals });
    expect(sent()).toEqual([1, 2, 3].map(() => watchOf([ONE, ["vitals"]])));
  });

  it("isn't watched during a logout, and is again when the logout failed", async () => {
    const { stores, sent, want } = setup();
    want(ONE, "vitals");
    await settle();

    stores.session.getState().beginLogout();
    await later(RENEW_EVERY_MS * 2);
    expect(sent()).toHaveLength(1);
    stores.session.getState().cancelLogout();
    await settle();

    expect(sent()).toHaveLength(2);
  });
});

describe("attaching", () => {
  it("again after a detach, as React does twice, goes on; detached, nothing is sent", async () => {
    const { watcher, sent, want } = setup();
    for (const step of undo.splice(0)) {
      step();
    }
    want(ONE, "vitals");
    await later(RENEW_EVERY_MS * 2);
    expect(sent()).toEqual([]);

    watcher.attach()();
    const detach = watcher.attach();
    await later(RENEW_EVERY_MS);
    expect(sent()).toHaveLength(2);
    detach();
    await later(RENEW_EVERY_MS * 3);

    expect(sent()).toHaveLength(2);
  });
});
