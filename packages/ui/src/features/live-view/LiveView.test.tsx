import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Suspense } from "react";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { MARKS } from "./form/caps";
import { LiveView } from "./index";
import type { LiveViewState } from "./state";
import { stubCanvas } from "./testing/canvas";
import { farm } from "./testing/farm";
import { tellWorld } from "./testing/world";
import { Telling } from "./testing/writer";

// Here there's neither a graphics card nor a worker: what both do is live-view.spec.ts's, in Edge.

/** A holder that has a bot's agent. */
function held(packFor = vi.fn(async () => null)) {
  const states: LiveViewState[] = [];
  let take: ((bytes: Uint8Array) => void) | undefined;
  const ended = vi.fn(() => {
    take = undefined;
  });
  const messages = vi.fn((next: (bytes: Uint8Array) => void) => {
    take = next;
    return ended;
  });
  const element = (jar = 1) => (
    <Suspense fallback="opening">
      <LiveView
        messages={messages}
        packFor={packFor}
        jar={jar}
        onState={(state) => states.push(state)}
      />
    </Suspense>
  );
  const tell = (name = "Bessie") => {
    const world = farm(MARKS);
    const entities = world.entities.map((one) => (one.id === 3 ? { ...one, name } : one));
    for (const bytes of tellWorld({ ...world, entities }, new Telling(), MARKS)) {
      take?.(bytes);
    }
  };
  return { element, states, messages, ended, tell, packFor, taking: () => take !== undefined };
}

/** The farm's faces are made here in the page, in slices: on a busy PC that takes its time. */
const DRAWN = { timeout: 4_000 };

// Transforming its chunk can take longer than a test waits for a role, on a PC with much to do.
beforeAll(async () => {
  await import("./LiveView");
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
    await screen.findByRole("img", { name: "Map, north up" });
    expect(screen.getByRole("status").textContent).toContain("This PC can't draw the bot's eyes");
    expect(screen.queryByRole("button")).toBeNull();
    expect(holder.states.at(-1)).toMatchObject({ eyes: "unavailable", big: "map" });
    fireEvent.keyDown(screen.getByRole("region"), { key: "m" });
    expect(holder.states.at(-1)?.big).toBe("map");
  });

  it("says in words where the bot stands and who is near, a server's text as text", async () => {
    const holder = held();
    render(holder.element());
    await screen.findByRole("region");
    act(() => holder.tell("<b>Bessie</b>"));
    await waitFor(() => expect(holder.states.at(-1)?.picture).toEqual({ kind: "current" }), DRAWN);
    const words = await screen.findByText(/The bot stands at 0, 64, 1 in overworld/, {}, DRAWN);
    expect(words.textContent).toContain("<b>Bessie</b> (cow), 14 blocks south");
    expect(words.querySelector("b")).toBeNull();
    expect(screen.getByRole("status").textContent).not.toContain("picture");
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
