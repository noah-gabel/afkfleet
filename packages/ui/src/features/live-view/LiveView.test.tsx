import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Suspense } from "react";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { MARKS } from "./form/caps";
import type { Message } from "./form/message";
import { LiveView, MapSigns } from "./index";
import { BIG_KEY } from "./kept";
import type { Clock } from "./rest";
import { ANSWER_WITHIN, OUT_OF_SIGHT, UNTOUCHED } from "./rest";
import type { LiveViewState } from "./state";
import { stubCanvas } from "./testing/canvas";
import { farm } from "./testing/farm";
import { tellWorld } from "./testing/world";
import { Telling } from "./testing/writer";

// Here there's neither a graphics card nor a worker: what both do is live-view.spec.ts's, in Edge.

/** A holder that has a bot's agent. */
function held(packFor = vi.fn(async () => null), clock?: Clock) {
  const states: LiveViewState[] = [];
  let take: ((bytes: Uint8Array) => void) | undefined;
  const ended = vi.fn(() => {
    take = undefined;
  });
  const messages = vi.fn((next: (bytes: Uint8Array) => void) => {
    take = next;
    return ended;
  });
  const element = (jar = 1, minimised?: boolean) => (
    <Suspense fallback="opening">
      <LiveView
        bot="AfkBot1"
        clock={clock}
        minimised={minimised}
        messages={messages}
        packFor={packFor}
        jar={jar}
        onState={(state) => states.push(state)}
      />
    </Suspense>
  );
  const tell = (name = "Bessie", entities = named(name), whole = true) => {
    const world = farm(MARKS);
    const telling = new Telling();
    const tell = (message: Message) =>
      telling.tell(message.kind === "moves" ? { ...message, whole } : message);
    const messages = tellWorld({ ...world, entities }, { tell } as unknown as Telling, MARKS);
    for (const bytes of messages) {
      take?.(bytes);
    }
  };
  return { element, states, messages, ended, tell, packFor, taking: () => take !== undefined };
}

/** The farm's people, with the cow called so. */
const named = (name: string) =>
  farm(MARKS).entities.map((one) => (one.id === 3 ? { ...one, name } : one));

/** The farm's faces are made here in the page, in slices: on a busy PC that takes its time. */
const DRAWN = { timeout: 4_000 };

// Transforming its chunk can take longer than a test waits for a role, on a PC with much to do.
beforeAll(async () => {
  await Promise.all([import("./LiveView"), import("./MapSigns")]);
}, 30_000);

beforeEach(() => {
  stubCanvas();
});

describe("LiveView", () => {
  it("is loaded when it's opened, and then hears the agent", async () => {
    const holder = held();
    render(holder.element());
    expect(screen.getByText("opening")).toBeTruthy();
    expect(await screen.findByRole("region", { name: "Live view" })).toBeTruthy();
    expect(holder.taking()).toBe(true);
    expect(screen.getByRole("status").textContent).toContain("Waiting for the first picture.");
  });

  it("shows the map alone on a PC without a graphics card, says so, and offers no other", async () => {
    const holder = held();
    render(holder.element());
    await screen.findByRole("application", { name: "Map, north up" });
    expect(screen.getByText(/^This PC can't draw what AfkBot1 sees/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: /large$/ })).toBeNull();
    expect(holder.states.at(-1)).toMatchObject({ eyes: "unavailable", big: "map" });
    fireEvent.keyDown(screen.getByRole("region"), { key: "m" });
    expect(holder.states.at(-1)?.big).toBe("map");
    // What the person chose elsewhere holds for a day with a graphics card.
    expect(localStorage.getItem(BIG_KEY)).toBeNull();
  });

  it("says in words where the bot stands and who is near, a server's text as text", async () => {
    const holder = held();
    render(holder.element());
    await screen.findByRole("region");
    act(() => holder.tell("<b>Bessie</b>"));
    await waitFor(() => expect(holder.states.at(-1)?.picture).toEqual({ kind: "current" }), DRAWN);
    await screen.findByText(/AfkBot1 stands at 0, 64, 1 in overworld/, {}, DRAWN);
    const name = await screen.findByText("<b>Bessie</b>", {}, DRAWN);
    expect(name.tagName).toBe("BDI");
    const line = name.closest("p");
    expect(line?.textContent).toContain("<b>Bessie</b> (cow), 14 blocks ");
    expect(line?.querySelector("b")).toBeNull();
    expect(screen.getByRole("status").textContent).not.toContain("picture");
  });

  it("says that nobody is near only once the picture is there", async () => {
    const holder = held();
    render(holder.element());
    await screen.findByRole("region");
    expect(screen.queryByText(/sees nobody/)).toBeNull();
    act(() => holder.tell("", [], false));
    await waitFor(() => expect(holder.states.at(-1)?.picture.kind).toBe("building"), DRAWN);
    await screen.findByText(/AfkBot1 stands at/, {}, DRAWN);
    expect(screen.queryByText(/sees nobody/)).toBeNull();
    act(() => holder.tell("", []));
    await screen.findByText("AfkBot1 sees nobody within 32 blocks.", {}, DRAWN);
  });

  it("asks whether anyone is there, goes on at a press, and keeps its words' places", async () => {
    let now = 0;
    const waits = new Set<() => void>();
    const clock: Clock = {
      now: () => now,
      after: (_, run) => {
        waits.add(run);
        return () => waits.delete(run);
      },
    };
    const pass = (ms: number) =>
      act(() => {
        now += ms;
        for (const run of [...waits]) {
          waits.delete(run);
          run();
        }
      });
    const holder = held(undefined, clock);
    const { rerender } = render(holder.element());
    await screen.findByRole("region");
    pass(UNTOUCHED);
    expect(screen.getByRole("alert").textContent).toContain("Are you still watching?");
    fireEvent.click(screen.getByRole("button", { name: "Keep watching" }));
    expect(screen.queryByRole("alert")).toBeNull();
    pass(UNTOUCHED);
    pass(ANSWER_WITHIN);
    expect(holder.states.at(-1)?.rest).toEqual({ kind: "ended" });
    fireEvent.click(screen.getByRole("button", { name: "Watch again" }));
    expect(holder.states.at(-1)?.rest).toEqual({ kind: "none" });
    rerender(holder.element(1, true));
    pass(OUT_OF_SIGHT);
    expect(holder.states.at(-1)?.rest).toEqual({ kind: "paused" });
    rerender(holder.element(1, false));
    expect(holder.states.at(-1)?.rest).toEqual({ kind: "none" });
  });

  it("has the map's signs in words, for the box behind the question mark", async () => {
    render(
      <Suspense>
        <MapSigns bot="AfkBot1" />
      </Suspense>,
    );
    await screen.findByText("A mob that hurts");
    expect(
      screen.getByText(/only what's open to the sky or to AfkBot1\. Nothing inside rock/),
    ).toBeTruthy();
  });

  it("asks for the pack by the picture's names, and again when the jar is another", async () => {
    const holder = held();
    const { rerender } = render(holder.element());
    await screen.findByRole("region");
    act(() => holder.tell());
    await waitFor(() => expect(holder.packFor).toHaveBeenCalledTimes(1), DRAWN);
    rerender(holder.element(2));
    await waitFor(() => expect(holder.packFor).toHaveBeenCalledTimes(2), DRAWN);
    expect(holder.messages).toHaveBeenCalledTimes(1);
  });

  it("stops hearing the agent when it's closed", async () => {
    const holder = held();
    const { unmount } = render(holder.element());
    await screen.findByRole("region");
    unmount();
    expect(holder.ended).toHaveBeenCalledOnce();
  });
});
