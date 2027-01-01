// The page's side of the live view's thread, for tests: what a core made, as the page would have it.
import { expect } from "vitest";

import { Core } from "../core/core";
import type { FromCore, MadeSection, Scene } from "../core/protocol";
import { bounds, type Quad, quadsOf } from "./quads";

/** A page that keeps what a core tells it, as the real one does. */
export class Page {
  now = 0;
  readonly heard: FromCore[] = [];
  /** The made sections by their picture's number. */
  readonly turns = new Map<number, Map<string, MadeSection>>();
  shown = -1;
  readonly core: Core;
  constructor(most?: number, pictures = 2048) {
    const send = (message: FromCore) => {
      this.heard.push(message);
      if (message.kind === "sections") {
        const sections = this.turns.get(message.turn) ?? new Map<string, MadeSection>();
        this.turns.set(message.turn, sections);
        // In the order of `Eyes.sections`: what goes first, then what's made.
        for (const key of message.gone) {
          expect(sections.delete(key), `${key} went, and was never there`).toBe(true);
        }
        for (const one of message.made) {
          sections.set(one.key, one);
        }
      } else if (message.kind === "show") {
        this.shown = message.turn;
      }
    };
    this.core = new Core({ now: () => this.now, send }, { pictures }, most);
  }
  take(...messages: Uint8Array[]): void {
    for (const bytes of messages) {
      this.core.handle({ kind: "message", bytes: bytes.slice() });
    }
  }
  work(): void {
    while (this.core.work(this.now)) {
      // One section a slice: the clock stands still, and every slice is over at once.
    }
  }
  dress(bytes: Uint8Array | null): void {
    this.core.handle({ kind: "pack", bytes: bytes?.slice() ?? null });
  }
  last<K extends FromCore["kind"]>(kind: K): Extract<FromCore, { kind: K }> | undefined {
    const backwards = [...this.heard].reverse();
    return backwards.find((one): one is Extract<FromCore, { kind: K }> => one.kind === kind);
  }
  count(kind: FromCore["kind"]): number {
    return this.heard.filter((one) => one.kind === kind).length;
  }
  get sections(): ReadonlyMap<string, MadeSection> {
    return this.turns.get(this.shown) ?? new Map();
  }
  /** Every face that's shown, at its place in the world. */
  get faces(): readonly { quad: Quad; low: readonly number[] }[] {
    return [...this.sections.values()].flatMap(({ x, y, z, solid, blended }) =>
      [...quadsOf(solid), ...quadsOf(blended)].map((quad) => ({
        quad,
        low: bounds(quad)[0].map((part, axis) => part + ([x, y, z][axis] ?? 0) * 16),
      })),
    );
  }
  get scene(): Scene | undefined {
    return this.last("scene")?.scene;
  }
  get standing(): string | undefined {
    return this.last("standing")?.picture.kind;
  }
}
