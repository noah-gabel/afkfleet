// The live view with made-up messages (ADR-0078): for development, and for live-view.spec.ts. It's
// part of the e2e build alone. Nothing in the app holds a live view yet, so this page is its
// holder: it hands it the messages a bot's agent would send, and the made-up pack of textures of
// fleet-textures' golden file. None of it is a picture or a model of Mojang's.
import { Suspense, useCallback, useState } from "react";

import { applyTheme, windowsTheme } from "../../../../packages/ui/src/app/theme";
import {
  type Clock,
  LiveView,
  type LiveViewState,
  MapSigns,
} from "../../../../packages/ui/src/features/live-view";
import { AIR, MARKS } from "../../../../packages/ui/src/features/live-view/form/caps";
import type { Bot, Message } from "../../../../packages/ui/src/features/live-view/form/message";
import { farm } from "../../../../packages/ui/src/features/live-view/testing/farm";
import { GOLDEN_MARKS, STORY } from "../../../../packages/ui/src/features/live-view/testing/golden";
import { packFor } from "../../../../packages/ui/src/features/live-view/testing/packs";
import { terrain } from "../../../../packages/ui/src/features/live-view/testing/terrain";
import {
  type MadeUpWorld,
  movesOf,
  shifted,
  tellWorld,
} from "../../../../packages/ui/src/features/live-view/testing/world";
import { Telling } from "../../../../packages/ui/src/features/live-view/testing/writer";
import type { ViewInfo } from "../../../../packages/ui/src/features/live-view/view";
import { LIVE_VIEW_HOOK } from "./marker";

/**
 * Where `far` is: the farm again, in the last chunks before the world's border. A number of 32 bits
 * knows only every second block there.
 */
const FAR = [29_999_936, 640, -29_999_936] as const;
const WORLDS = ["farm", "far", "hills", "terrain", "golden"] as const;
type WorldName = (typeof WORLDS)[number];

const madeUp = (world: WorldName): MadeUpWorld =>
  world === "terrain" || world === "hills"
    ? terrain(world === "terrain")
    : world === "far"
      ? shifted(farm(MARKS), FAR)
      : farm(MARKS);

/** What a spec does with the page. Every place in it is the farm's, also where that's far away. */
export interface LiveViewHook {
  /** Every state so far, the newest last. */
  readonly states: LiveViewState[];
  info(): ViewInfo | undefined;
  /** Tells a world from its start, but its last messages, as many as `but` says. */
  play(world: WorldName, but?: number): void;
  /**
   * Makes a world's messages, which `play` then tells: so only the view's own work is measured.
   * `without` are chunks its agent doesn't have. Answers how many bytes they are.
   */
  prepare(world: WorldName, without?: readonly (readonly [number, number])[]): number;
  /** Tells where the bot is now. */
  move(bot: Partial<Bot>, jumped?: boolean): void;
  /** Tells that a block of the farm is gone. */
  dig(x: number, y: number, z: number): void;
  /** Puts a stone into the farm and takes it away, in turn, and draws after each time. */
  rebuild(times: number): Promise<void>;
  /** Tells a message that never arrives. */
  lose(): void;
  /** Tells another release's message. */
  otherVersion(): void;
  /** Lets so many ms pass on the view's clock, as far as it asks whether anyone still watches. */
  skip(ms: number): void;
}

/** The PC's clock, which a spec can put forward. */
class SkippingClock implements Clock {
  private ahead = 0;
  private readonly waiting = new Set<{ readonly at: number; readonly run: () => void }>();

  now(): number {
    return Date.now() + this.ahead;
  }

  after(ms: number, run: () => void): () => void {
    const one = { at: this.now() + ms, run };
    this.waiting.add(one);
    return () => this.waiting.delete(one);
  }

  skip(ms: number): void {
    this.ahead += ms;
    for (const one of [...this.waiting]) {
      if (one.at <= this.now() && this.waiting.delete(one)) {
        one.run();
      }
    }
  }
}

/** The page's agent: what it told, and to whom. */
class Agent implements LiveViewHook {
  readonly states: LiveViewState[] = [];
  readonly clock = new SkippingClock();
  asked: (() => ViewInfo) | undefined;
  take: ((bytes: Uint8Array) => void) | undefined;
  private picture = 0;
  private telling = new Telling();
  private world: MadeUpWorld = farm(MARKS);
  /** Where the farm is that was played last. */
  private from: readonly [number, number, number] = [0, 0, 0];
  private readonly prepared = new Map<WorldName, Uint8Array[]>();

  info() {
    return this.asked?.();
  }

  private tell(message: Message): void {
    this.take?.(this.telling.tell(message));
  }

  skip(ms: number): void {
    this.clock.skip(ms);
  }

  prepare(world: WorldName, without: readonly (readonly [number, number])[] = []): number {
    this.picture += 1;
    this.telling = new Telling(this.picture);
    this.world = madeUp(world);
    this.from = world === "far" ? FAR : [0, 0, 0];
    const [dx, , dz] = this.from;
    const gone = without.map(([x, z]) => [x + dx / 16, z + dz / 16] as const);
    const messages =
      world === "golden"
        ? STORY.map(([, bytes]) => bytes)
        : tellWorld({ ...this.world, without: gone }, this.telling, MARKS);
    this.prepared.set(world, messages);
    return messages.reduce((sum, { length }) => sum + length, 0);
  }

  play(world: WorldName, but = 0): void {
    if (!this.prepared.has(world)) {
      this.prepare(world);
    }
    const messages = this.prepared.get(world) ?? [];
    this.prepared.delete(world);
    for (const bytes of messages.slice(0, messages.length - but)) {
      this.take?.(bytes);
    }
  }

  move(bot: Partial<Bot>, jumped = false): void {
    const [dx, dy, dz] = this.from;
    const was = this.world.bot;
    const { x = was.x - dx, y = was.y - dy, z = was.z - dz } = bot;
    this.world = { ...this.world, bot: { ...was, ...bot, x: x + dx, y: y + dy, z: z + dz } };
    this.tell(movesOf(this.world, { jumped, seen: [] }));
  }

  dig(x: number, y: number, z: number): void {
    this.put([x, y, z], AIR);
  }

  private put(place: readonly [number, number, number], code: number): void {
    const [x = 0, y = 0, z = 0] = place.map((at, axis) => at + (this.from[axis] ?? 0));
    const cell = ((y & 15) << 8) | ((z & 15) << 4) | (x & 15);
    const now = { cells: Uint16Array.of(cell), codes: Uint16Array.of(code) };
    this.tell({
      kind: "changes",
      changes: [{ chunk: { x: x >> 4, z: z >> 4 }, y: y >> 4, now }],
    });
  }

  async rebuild(times: number): Promise<void> {
    const stone = MARKS + this.world.names.findIndex(({ text }) => text === "minecraft:stone");
    for (let n = 0; n < times; n += 1) {
      const before = this.info()?.eyes?.drawn;
      this.put([8, 64, 8], n % 2 === 0 ? stone : AIR);
      while (this.info()?.eyes?.drawn === before) {
        await new Promise((resolve) => requestAnimationFrame(resolve));
      }
    }
  }

  lose(): void {
    this.telling.tell({ kind: "skipped" });
    this.tell({ kind: "skipped" });
  }

  otherVersion(): void {
    const begin = tellWorld(farm(MARKS), new Telling(this.picture + 1), MARKS)[0]?.slice();
    if (begin !== undefined) {
      // Behind the kind and the two numbers: the form's version.
      begin[9] = 99;
      this.take?.(begin);
    }
  }
}

// The theme follows Windows, as the app's does before anyone chose another.
const windows = window.matchMedia("(prefers-color-scheme: dark)");
applyTheme(windowsTheme());
windows.addEventListener("change", () => applyTheme(windowsTheme()));

/** Where the made-up bot's job is done: at the hut's wall. */
const SPOT = { world: "minecraft:overworld", x: 0, z: 1 };
/** Fixed, so that a busy runner draws what every other one does; `own` lets the view find it out. */
const PACES: Readonly<Record<string, boolean | undefined>> = { slow: true, own: undefined };

const agent = new Agent();
Object.defineProperty(window, LIVE_VIEW_HOOK, { value: agent });

export default function LiveViewPage() {
  const asked = new URLSearchParams(window.location.search);
  const first = WORLDS.find((name) => name === asked.get("world"));
  const [golden, setGolden] = useState(first === "golden");
  const [open, setOpen] = useState(asked.get("open") !== "no");
  const pace = asked.get("pace") ?? "";
  const [jar, setJar] = useState(asked.get("jar") === "no" ? 0 : 1);
  const messages = useCallback(
    (take: (bytes: Uint8Array) => void) => {
      agent.take = take;
      if (first !== undefined) {
        agent.play(first);
      }
      return () => {
        agent.take = undefined;
        agent.asked = undefined;
      };
    },
    [first],
  );
  const button = "rounded-md border px-2 py-1 text-sm";
  const play = (world: WorldName) => {
    setGolden(world === "golden");
    // The view begins anew for other marks, and hears what's told from then on.
    setTimeout(() => agent.play(world), 50);
  };
  return (
    <main className="mx-auto flex max-w-5xl flex-col gap-3 p-4">
      <h1 className="font-semibold text-lg">The live view, made up</h1>
      <div className="flex flex-wrap gap-2">
        {WORLDS.map((world) => (
          <button key={world} type="button" className={button} onClick={() => play(world)}>
            Play the {world}
          </button>
        ))}
        <button type="button" className={button} onClick={() => agent.lose()}>
          Lose a message
        </button>
        <button type="button" className={button} onClick={() => setJar((now) => 1 - now)}>
          {jar === 1 ? "Take the textures away" : "Give it textures"}
        </button>
        <button type="button" className={button} onClick={() => setOpen((now) => !now)}>
          {open ? "Close the view" : "Open the view"}
        </button>
        <button
          type="button"
          className={button}
          onClick={() =>
            applyTheme(document.documentElement.classList.contains("dark") ? "light" : "dark")
          }
        >
          Light or dark
        </button>
      </div>
      {open && (
        <Suspense fallback={<p>Opening.</p>}>
          <LiveView
            bot="AfkBot1"
            spot={SPOT}
            clock={agent.clock}
            slow={pace in PACES ? PACES[pace] : false}
            messages={messages}
            packFor={async (states) => (jar === 1 ? packFor(states) : null)}
            jar={jar}
            onState={(state) => agent.states.push(state)}
            onOpen={(info) => {
              agent.asked = info;
            }}
            marks={golden ? GOLDEN_MARKS : undefined}
          />
          <details>
            <summary className="text-sm">What the map's signs mean</summary>
            <MapSigns bot="AfkBot1" />
          </details>
        </Suspense>
      )}
    </main>
  );
}
