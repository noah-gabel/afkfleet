// When the view rests, so that nobody holds a bot's machine for a picture nobody sees (the user's
// rule, D7-3): a minute after its window was minimised or hidden it pauses, and comes back by
// itself. After an hour without a touch it asks whether anyone is still watching, and ends half a
// minute later. Whether another window has the focus says nothing: a view on a second monitor goes
// on.

/** How long the window may be out of sight, in ms. */
export const OUT_OF_SIGHT = 60_000;
/** How long nobody may touch the app before it asks, and how long it waits for an answer. */
export const UNTOUCHED = 60 * 60_000;
export const ANSWER_WITHIN = 30_000;

export type Rest =
  /** It's watched: the agent is to send. */
  | { readonly kind: "none" }
  /** "Are you still watching?", until `endsAt` on the clock the view was given. */
  | { readonly kind: "asks"; readonly endsAt: number }
  /** Its window is out of sight. It goes on by itself once it's back. */
  | { readonly kind: "paused" }
  /** Nobody answered. It goes on when the person says so. */
  | { readonly kind: "ended" };

/** A clock that goes on while the PC sleeps, and calls back. */
export interface Clock {
  now(): number;
  /** Calls `run` in so many ms at the earliest, and answers what takes that back. */
  after(ms: number, run: () => void): () => void;
}

export const CLOCK: Clock = {
  now: () => Date.now(),
  after: (ms, run) => {
    const timer = setTimeout(run, ms);
    return () => clearTimeout(timer);
  },
};

export class Watching {
  private readonly clock: Clock;
  private readonly told: (rest: Rest) => void;
  private state: Rest = { kind: "none" };
  private touched: number;
  private hiddenSince: number | undefined;
  private timer: (() => void) | undefined;

  constructor(clock: Clock, told: (rest: Rest) => void) {
    this.clock = clock;
    this.told = told;
    this.touched = clock.now();
    this.look();
  }

  get rest(): Rest {
    return this.state;
  }

  /** The window went out of sight, or came back. */
  hidden(hidden: boolean): void {
    if (hidden === (this.hiddenSince !== undefined)) {
      return;
    }
    this.hiddenSince = hidden ? this.clock.now() : undefined;
    if (!hidden && this.state.kind === "paused") {
      // Whoever brings the window back is there.
      this.goOn();
    } else {
      this.look();
    }
  }

  /** Someone moved the pointer or pressed something in the app. */
  touch(): void {
    this.touched = this.clock.now();
    if (this.state.kind === "asks") {
      this.goOn();
    }
  }

  /** The person wants to watch on. */
  goOn(): void {
    this.touched = this.clock.now();
    this.become({ kind: "none" });
    this.look();
  }

  close(): void {
    this.timer?.();
    this.timer = undefined;
  }

  /** Does what's due, and waits for what's next. */
  private look(): void {
    this.timer?.();
    this.timer = undefined;
    const { kind } = this.state;
    if (kind === "paused" || kind === "ended") {
      return;
    }
    const now = this.clock.now();
    const pauses = (this.hiddenSince ?? Number.POSITIVE_INFINITY) + OUT_OF_SIGHT;
    const asks = this.touched + UNTOUCHED;
    const ends = this.state.kind === "asks" ? this.state.endsAt : Number.POSITIVE_INFINITY;
    if (now >= pauses) {
      this.become({ kind: "paused" });
      return;
    }
    if (now >= ends) {
      this.become({ kind: "ended" });
      return;
    }
    if (kind === "none" && now >= asks) {
      this.become({ kind: "asks", endsAt: now + ANSWER_WITHIN });
      this.look();
      return;
    }
    const next = Math.min(pauses, ends, kind === "none" ? asks : Number.POSITIVE_INFINITY);
    this.timer = this.clock.after(next - now, () => this.look());
  }

  private become(rest: Rest): void {
    if (rest.kind !== this.state.kind) {
      this.state = rest;
      this.told(rest);
    }
  }
}
