// A bot's live facts on its screen (Plan.md P18.7; ADR-0063; docs/ui-contract.md, "A bot's live
// facts"): what's asked, every value as it changes, and every state in which one isn't known.
import { act, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { ApiClient } from "../../api/ApiClient";
import { fakeWatch } from "../../api/FakeApiClient";
import type { BotFacts } from "../../generated/BotFacts";
import type { ErrorCode } from "../../generated/ErrorCode";
import type { GrantLevel } from "../../generated/GrantLevel";
import type { WatchRequest } from "../../generated/WatchRequest";
import type { WatchStatus } from "../../generated/WatchStatus";
import { formatClockSeconds } from "../../lib/time";
import { account } from "../../test/accounts";
import { answerOf, everySlot, factsFrame, item, PLACE, slotOf, watchOf } from "../../test/facts";
import { bot, botFrame, botId, disconnected, event, refetch } from "../../test/live";
import { fakeTime } from "../../test/renderApp";
import { atBot } from "../../test/signedIn";
import { refusal } from "../../test/signIn";

const ID = botId(1);

afterEach(() => {
  vi.useRealTimers();
});

/** Bot 1, for a viewer at `level`. */
const seenAt = (level: GrantLevel) => bot(1, { account: account(1, { level }) });

const HELMET = item("minecraft:diamond_helmet");
const PICKAXE = {
  ...item("minecraft:diamond_pickaxe"),
  name: "<b>Old Faithful</b>",
  lore: ["Mined 1,250"],
  enchantments: [{ id: "minecraft:efficiency", level: 5 }],
  durability: 1500,
};

/** Everything known: a helmet on, a pickaxe in its hand, bread in the main rows. */
const WHOLE: BotFacts = {
  vitals: { health: 13.5, max_health: 20, food: 17 },
  place: PLACE,
  held: 0,
  slots: everySlot({ 5: HELMET, 9: item("minecraft:bread", 12) }).map((slot) =>
    slot.slot === 36 ? { slot: 36, item: PICKAXE, max_durability: 1561 } : slot,
  ),
};

/** Bot 1's screen, its live facts answered with `facts`. */
async function live(
  facts: BotFacts,
  {
    level = "manage",
    status = "watching",
    handlers = {},
  }: { level?: GrantLevel; status?: WatchStatus; handlers?: Partial<ApiClient> } = {},
) {
  const time = fakeTime();
  const watch = fakeWatch();
  const app = await atBot(
    ID,
    {
      bot: async () => seenAt(level),
      watchEvents: watch.handler,
      watchFacts: async ({ bots }) =>
        answerOf(...bots.map(({ bot_id }) => [bot_id, facts, status] as const)),
      ...handlers,
    },
    { advanceTimers: time.advanceTimers },
  );
  await screen.findByRole("heading", { name: "Live" });
  await time.advance(0);
  return {
    app,
    time,
    card: () => screen.getByRole("region", { name: "Live" }),
    /** Pushes `updates` into the events' watch, letting the queries and React settle. */
    push: async (...updates: Parameters<ReturnType<typeof watch.latest>["push"]>[0][]) => {
      act(() => {
        for (const update of updates) {
          watch.latest().push(update);
        }
      });
      await time.advance(1);
    },
    /** Every watch of live facts sent so far. */
    sent: () =>
      app.fake.calls
        .filter((call) => call.method === "watchFacts")
        .map((call) => call.args[0] as WatchRequest),
  };
}

/** The value beside `label` in `card`. */
function value(card: HTMLElement, label: string): string | null {
  return within(card).getByText(label, { selector: "dt" }).nextElementSibling?.textContent ?? null;
}

/** The rows of `card`'s inventory: each its label, then its lines. */
function rows(card: HTMLElement): string[][] {
  const list = within(card).getByRole("list", { name: "Inventory" });
  return within(list)
    .getAllByRole("listitem")
    .map((row) => [...row.querySelectorAll("p")].map((line) => line.textContent ?? ""));
}

/** The row of `card` whose label is `label`. */
function row(card: HTMLElement, label: string): HTMLElement {
  const found = within(card)
    .getAllByRole("listitem")
    .find((one) => within(one).queryByText(label) !== null);
  if (found === undefined) {
    throw new Error(`no row ${label}`);
  }
  return found;
}

describe("a bot's live facts", () => {
  it("are watched while its screen is open, the place too for a manager, and ended after it", async () => {
    const { app, sent } = await live(WHOLE);
    expect(sent()).toEqual([watchOf([ID, ["vitals", "place", "inventory"]])]);

    await act(() => app.runtime.router.navigate({ to: "/home" }));
    await screen.findByRole("heading", { name: "Bots" });

    expect(sent().slice(1)).toEqual([{ bots: [] }]);
    expect(app.runtime.stores.facts.getState().book.bots.size).toBe(0);
  });

  it.each(["view", "control"] as const)("leave the place out for a viewer at %s", async (level) => {
    const { sent, card } = await live(WHOLE, { level });

    expect(sent()).toEqual([watchOf([ID, ["vitals", "inventory"]])]);
    expect(value(card(), "Health")).toBe("13.5 of 20");
    expect(within(card()).queryByText("Position")).toBeNull();
    expect(within(card()).queryByText("Dimension")).toBeNull();
  });

  it("show each value as a number with its label", async () => {
    const { card } = await live(WHOLE);

    expect(value(card(), "Health")).toBe("13.5 of 20");
    expect(value(card(), "Hunger")).toBe("17 of 20");
    expect(value(card(), "In its hand")).toBe("Hotbar 1 (slot 36)");
    expect(value(card(), "Position")).toBe("12.5, 64, -300.2");
    expect(value(card(), "Dimension")).toBe("minecraft:overworld");
  });

  it("show every slot, by its number: each item's every field, as plain text, and the empty ones", async () => {
    const { card } = await live(WHOLE);

    expect(rows(card())).toEqual([
      ["Slot 5 · head", "minecraft:diamond_helmet × 1", "minecraft:diamond_helmet"],
      ["Slot 6 · chest", "Empty"],
      ["Slot 7 · legs", "Empty"],
      ["Slot 8 · feet", "Empty"],
      ["Slot 9", "minecraft:bread × 12", "minecraft:bread"],
      ["Slots 10–35", "Empty"],
      [
        "Slot 36 · hotbar 1, in its hand",
        "minecraft:diamond_pickaxe × 1",
        "<b>Old Faithful</b>",
        "Mined 1,250",
        "Enchantments: minecraft:efficiency 5",
        "1500 of 1561 uses left",
      ],
      ["Slots 37–44", "Empty"],
      ["Slot 45 · offhand", "Empty"],
    ]);
    expect(card().querySelector("b")).toBeNull();
  });

  it("change with each event, and only what it names", async () => {
    const { card, push } = await live(WHOLE);

    await push(factsFrame(ID, { vitals: { health: 4, max_health: 20, food: 17 } }));
    expect(value(card(), "Health")).toBe("4 of 20");
    expect(value(card(), "Position")).toBe("12.5, 64, -300.2");

    await push(factsFrame(ID, { held: 8, slots: [slotOf(9)] }));
    expect(value(card(), "In its hand")).toBe("Hotbar 9 (slot 44)");
    expect(rows(card())[4]).toEqual(["Slots 9–35", "Empty"]);
    expect(value(card(), "Health")).toBe("4 of 20");
  });
});

describe("what isn't known", () => {
  /** That every value of `card` is a placeholder: no number, nothing empty, no error. */
  function expectNothingKnown(card: HTMLElement) {
    for (const label of ["Health", "Hunger", "In its hand", "Position", "Dimension"]) {
      expect(value(card, label)).toBe("Not known");
    }
    expect(rows(card).map((lines) => lines.slice(1))).toEqual(
      Array.from({ length: 6 }, () => ["Not known"]),
    );
    expect(within(card).queryByText("Empty")).toBeNull();
    expect(within(card).queryByRole("alert")).toBeNull();
  }

  it("is a placeholder for every value: before an answer, and in one that knows nothing", async () => {
    const { card } = await live({}, { handlers: { watchFacts: () => new Promise(() => {}) } });
    expectNothingKnown(card());
  });

  it("is a placeholder for every value once the bot left its world", async () => {
    const { card, push } = await live(WHOLE);

    await push(factsFrame(ID, { forgotten: ["vitals", "place", "inventory"] }));

    expectNothingKnown(card());
  });

  it("is a placeholder too when the watch is refused, never an error", async () => {
    const { card } = await live(
      {},
      {
        handlers: {
          watchFacts: async () => {
            throw refusal(500, "internal");
          },
        },
      },
    );

    expectNothingKnown(card());
  });

  it("is a placeholder for the value alone when only it's missing", async () => {
    const { card } = await live({ vitals: { health: 20 } });

    expect(value(card(), "Health")).toBe("20");
    expect(value(card(), "Hunger")).toBe("Not known");
  });

  it.each([
    ["agent_too_old", "The bot's agent is too old to send live values. It needs an update."],
    ["resting" as WatchStatus, "No live values come for this bot."],
  ] as const)("is told in words instead for the status %s", async (status, sentence) => {
    const { card } = await live({}, { status });

    expect(card().textContent).toBe(`Live${sentence}`);
  });
});

describe("a server older than live facts", () => {
  /** Bot 1's screen beside it: the bot is there, and every watch is answered 404. */
  async function older() {
    let updated = false;
    const page = await live(WHOLE, {
      handlers: {
        bots: async () => ({ items: [seenAt("manage")] }),
        watchFacts: async ({ bots }) => {
          if (updated) {
            return answerOf(...bots.map(({ bot_id }) => [bot_id, WHOLE] as const));
          }
          throw refusal(404, "not_found");
        },
      },
    });
    return {
      ...page,
      update: () => {
        updated = true;
      },
    };
  }

  it("has the card say that nothing comes, for good, and no placeholder", async () => {
    const { card, time, sent } = await older();
    expect(card().textContent).toBe("LiveNo live values come for this bot.");

    await time.advance(65_000);

    expect(sent().length).toBeGreaterThan(5);
    expect(card().textContent).toBe("LiveNo live values come for this bot.");
  });

  it("gives its values from the next renewal once it's updated", async () => {
    const { card, time, update } = await older();

    update();
    await time.advance(10_000);

    expect(value(card(), "Health")).toBe("13.5 of 20");
  });
});

describe("a slot that stops being known", () => {
  const OPEN = factsFrame(ID, {
    slots: [5, 6, 7, 8, 45].map((slot) => ({ slot, unknown: true })),
  });

  it("keeps showing what it last held while a container is open, and fades after 10 seconds", async () => {
    const hidden = new Set([5, 6, 7, 8, 45]);
    let open = false;
    const { card, push, time } = await live(WHOLE, {
      handlers: {
        // The watch is renewed meanwhile, and says the same as the events.
        watchFacts: async () => {
          const slots = (WHOLE.slots ?? []).map((slot) =>
            open && hidden.has(slot.slot) ? { slot: slot.slot, unknown: true } : slot,
          );
          return answerOf([ID, { ...WHOLE, slots }]);
        },
      },
    });
    const before = rows(card());
    const opened = new Date().toISOString();

    open = true;
    await push(OPEN);
    await time.advance(9_000);
    expect(rows(card())).toEqual(before);
    expect(card().querySelector("[data-faded]")).toBeNull();

    await time.advance(1_500);
    const since = `Not known since ${formatClockSeconds(opened)}`;
    expect(rows(card())[0]).toEqual([...(before[0] ?? []), since]);
    expect(rows(card())[1]).toEqual(["Slot 6 · chest", "Empty", since]);
    expect(rows(card())[4]).toEqual(before[4]);
    expect(card().querySelectorAll("[data-faded]")).toHaveLength(5);
    expect(row(card(), "Slot 5 · head").dataset.faded).toBe("true");

    await push(
      factsFrame(ID, { slots: [slotOf(5, HELMET), ...[6, 7, 8, 45].map((n) => slotOf(n))] }),
    );
    expect(rows(card())).toEqual(before);
    expect(card().querySelector("[data-faded]")).toBeNull();
  });

  it("is a placeholder, never empty, when the page never knew it", async () => {
    const { card } = await live({
      held: 0,
      slots: everySlot().map((slot) => (slot.slot === 5 ? { slot: 5, unknown: true } : slot)),
    });

    expect(rows(card())[0]).toEqual(["Slot 5 · head", "Not known"]);
    expect(rows(card())[1]).toEqual(["Slot 6 · chest", "Empty"]);
  });
});

describe("a watch that ran out", () => {
  const LAST_KNOWN = "Live values paused. This is the last known state.";
  const REFUSED: readonly (readonly [number, ErrorCode])[] = [
    [429, "rate_limited"],
    [500, "internal"],
  ];

  /** Bot 1's screen, its first watch granted with `facts`; `refuse` says how the next ones end. */
  async function granted(facts: BotFacts, status: WatchStatus = "watching") {
    let refused: readonly [number, ErrorCode] | null = null;
    const page = await live(facts, {
      handlers: {
        watchFacts: async ({ bots }) => {
          if (refused !== null) {
            throw refusal(...refused);
          }
          return answerOf(...bots.map(({ bot_id }) => [bot_id, facts, status] as const));
        },
      },
    });
    return {
      ...page,
      refuse: (next: readonly [number, ErrorCode] | null) => {
        refused = next;
      },
      mark: () => within(page.card()).queryByText(LAST_KNOWN),
    };
  }

  it.each(REFUSED)(
    "says once that it's the last known state while renewals answer %s, keeping every value",
    async (status, code) => {
      const { card, time, refuse, mark } = await granted(WHOLE);
      const values = () => [value(card(), "Health"), value(card(), "Position"), rows(card())];
      const before = values();

      refuse([status, code]);
      await time.advance(29_000);
      expect(mark()).toBeNull();
      await time.advance(1_500);

      expect(mark()).toBeTruthy();
      expect(values()).toEqual(before);

      refuse(null);
      await time.advance(10_000);
      expect(mark()).toBeNull();
      expect(values()).toEqual(before);
    },
  );

  it("is said when it runs out, though nothing is asked and nothing comes just then", async () => {
    let asked = 0;
    const { card, time, sent } = await live(WHOLE, {
      handlers: {
        watchFacts: async ({ bots }) => {
          asked += 1;
          if (asked > 1) {
            // Sent after 10 seconds: the next one goes out after 35.
            throw refusal(429, "rate_limited", { retry_after_secs: 25 });
          }
          return answerOf(...bots.map(({ bot_id }) => [bot_id, WHOLE] as const));
        },
      },
    });

    await time.advance(29_000);
    expect(within(card()).queryByText(LAST_KNOWN)).toBeNull();
    await time.advance(1_500);

    expect(within(card()).getByText(LAST_KNOWN)).toBeTruthy();
    expect(sent()).toHaveLength(2);
  });

  it("isn't said while renewals are granted", async () => {
    const { time, mark } = await granted(WHOLE);

    await time.advance(65_000);

    expect(mark()).toBeNull();
  });

  it("isn't said where no watch was ever granted: there's nothing it could mean", async () => {
    const { card, time } = await live(
      {},
      {
        handlers: {
          watchFacts: async () => {
            throw refusal(500, "internal");
          },
        },
      },
    );

    await time.advance(65_000);

    expect(value(card(), "Health")).toBe("Not known");
    expect(within(card()).queryByText(LAST_KNOWN)).toBeNull();
  });

  it("is said beside what the card says of a bot whose agent is too old", async () => {
    const { card, time, refuse } = await granted({}, "agent_too_old");
    const before = card().textContent ?? "";

    refuse([500, "internal"]);
    await time.advance(30_500);

    expect(card().textContent).toBe(before.replace(/^Live/, `Live${LAST_KNOWN}`));
  });

  it("is told to a screen reader once, when it changes", async () => {
    const { card, time, refuse } = await granted(WHOLE);
    const status = within(card()).getByRole("status");
    expect(status.textContent).toBe("");

    refuse([500, "internal"]);
    await time.advance(30_500);

    expect(within(card()).getByRole("status")).toBe(status);
    expect(status.textContent).toBe(LAST_KNOWN);
  });
});

describe("the page around it", () => {
  it("keeps the last values while live updates are down", async () => {
    const { card, push } = await live(WHOLE);

    await push(refetch(), disconnected(8));

    expect(screen.getByText("Live updates paused. Reconnecting in 8 s.")).toBeTruthy();
    expect(value(card(), "Health")).toBe("13.5 of 20");
    expect(rows(card())[0]?.[1]).toBe("minecraft:diamond_helmet × 1");
  });

  it("asks the place once the person manages the bot, and drops it once they don't", async () => {
    const { card, push, sent } = await live(WHOLE, { level: "view" });

    await push(botFrame(seenAt("manage")));
    expect(sent().at(-1)).toEqual(watchOf([ID, ["vitals", "place", "inventory"]]));
    expect(value(card(), "Position")).toBe("12.5, 64, -300.2");

    await push(factsFrame(ID, { forgotten: ["place"] }), botFrame(seenAt("control")));
    expect(sent().at(-1)).toEqual(watchOf([ID, ["vitals", "inventory"]]));
    expect(within(card()).queryByText("Position")).toBeNull();
  });

  it("ends with the bot when it's removed", async () => {
    let gone = false;
    const { app, push, sent } = await live(WHOLE, {
      handlers: {
        bot: async () => {
          if (gone) {
            throw refusal(404, "not_found");
          }
          return seenAt("manage");
        },
      },
    });

    gone = true;
    await push(event({ type: "bot_removed", bot_id: ID }));

    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.queryByRole("region", { name: "Live" })).toBeNull();
    expect(app.runtime.stores.facts.getState().book.bots.size).toBe(0);
    expect(sent().at(-1)).toEqual({ bots: [] });
  });

  it("holds nothing outside the app's memory", async () => {
    const { app } = await live(WHOLE);

    const cached = JSON.stringify(
      app.runtime.queryClient
        .getQueryCache()
        .getAll()
        .map((query) => query.state.data),
    );

    expect(cached).not.toContain("-300.25");
    expect(JSON.stringify({ ...localStorage })).not.toContain("300");
  });
});
