import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { MARKS } from "../form/caps";
import { farm } from "../testing/farm";
import { tellWorld } from "../testing/world";
import { Telling } from "../testing/writer";
import { openHost } from "./host";
import type { FromCore } from "./protocol";

const messages = () => tellWorld(farm(MARKS), new Telling(), MARKS);

describe("a host without workers", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("makes the picture between the page's own tasks, a slice at a time", async () => {
    vi.stubGlobal("Worker", undefined);
    const heard: FromCore[] = [];
    const host = openHost(
      (message) => heard.push(message),
      () => {},
    );
    host.send({ kind: "open", pictures: 2048 });
    for (const bytes of messages()) {
      host.send({ kind: "message", bytes: bytes.slice() });
    }
    // Nothing is made before the page had its turn.
    expect(heard.filter(({ kind }) => kind === "sections")).toEqual([]);
    await vi.runAllTimersAsync();
    expect(heard.filter(({ kind }) => kind === "sections").length).toBeGreaterThan(0);
    expect(heard.filter(({ kind }) => kind === "map").length).toBeGreaterThan(0);
    host.close();
  });

  it("answers nothing once it's closed", async () => {
    vi.stubGlobal("Worker", undefined);
    const heard: FromCore[] = [];
    const host = openHost(
      (message) => heard.push(message),
      () => {},
    );
    host.send({ kind: "open", pictures: 2048 });
    for (const bytes of messages()) {
      host.send({ kind: "message", bytes: bytes.slice() });
    }
    host.close();
    const before = heard.length;
    await vi.runAllTimersAsync();
    expect(heard).toHaveLength(before);
    expect(vi.getTimerCount()).toBe(0);
    for (const bytes of messages()) {
      host.send({ kind: "message", bytes: bytes.slice() });
    }
    expect(vi.getTimerCount()).toBe(0);
    expect(heard).toHaveLength(before);
  });

  it("answers nothing more once one of its answers closed it", async () => {
    vi.stubGlobal("Worker", undefined);
    const heard: FromCore["kind"][] = [];
    const host = openHost(
      ({ kind }) => {
        heard.push(kind);
        if (kind === "sections") {
          // More of them were to come in the same slice.
          host.close();
        }
      },
      () => {},
    );
    host.send({ kind: "open", pictures: 2048 });
    for (const bytes of messages()) {
      host.send({ kind: "message", bytes: bytes.slice() });
    }
    await vi.runAllTimersAsync();
    expect(heard.at(-1)).toBe("sections");
    expect(heard.filter((kind) => kind === "sections")).toHaveLength(1);
  });
});

describe("a host with a worker", () => {
  const made: FakeWorker[] = [];
  class FakeWorker {
    readonly options: unknown;
    readonly posted: [unknown, unknown[]][] = [];
    ended = false;
    onmessage: ((event: { data: FromCore }) => void) | null = null;
    onerror: (() => void) | null = null;
    onmessageerror: (() => void) | null = null;
    constructor(_: URL, options: unknown) {
      this.options = options;
      made.push(this);
    }
    postMessage(message: unknown, transfer: unknown[]) {
      this.posted.push([message, transfer]);
    }
    terminate() {
      this.ended = true;
    }
  }

  it("hands messages over without a copy, and ends the worker with the view", () => {
    vi.stubGlobal("Worker", FakeWorker);
    const heard: FromCore[] = [];
    const broke = vi.fn();
    const host = openHost((message) => heard.push(message), broke);
    const worker = made.at(-1);
    expect(worker?.options).toEqual({ type: "module" });
    const bytes = Uint8Array.of(1, 2);
    host.send({ kind: "message", bytes });
    host.send({ kind: "pack", bytes: null });
    expect(worker?.posted.map(([, transfer]) => transfer)).toEqual([[bytes.buffer], []]);
    worker?.onmessage?.({ data: { kind: "show", turn: 1, empty: true } });
    expect(heard).toHaveLength(1);
    worker?.onerror?.();
    expect(broke).toHaveBeenCalledOnce();
    host.close();
    expect(worker?.ended).toBe(true);
  });
});
