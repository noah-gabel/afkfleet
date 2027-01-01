// A plain canvas that only remembers what was drawn on it: jsdom has none.
import { vi } from "vitest";

/** One thing that was drawn: what was called, with what, and the colour it was filled with. */
export interface Stroke {
  readonly call: string;
  readonly args: readonly unknown[];
  readonly fill: unknown;
  readonly canvas: HTMLCanvasElement;
}

/** From now on every canvas draws like this, until the test ends; `webgl2` stays missing. */
export function stubCanvas(): Stroke[] {
  const strokes: Stroke[] = [];
  const contexts = new WeakMap<HTMLCanvasElement, object>();
  vi.stubGlobal(
    "ImageData",
    class {
      readonly data: Uint8ClampedArray;
      constructor(data: Uint8ClampedArray) {
        this.data = data;
      }
    },
  );
  const getContext = function (this: HTMLCanvasElement, kind: string) {
    if (kind !== "2d") {
      return null;
    }
    const held: Record<string, unknown> = { fillStyle: "" };
    const context =
      contexts.get(this) ??
      new Proxy(held, {
        get: (_, name: string) =>
          name in held
            ? held[name]
            : name === "measureText"
              ? (text: string) => ({ width: text.length * 6 })
              : (...args: unknown[]) =>
                  strokes.push({ call: name, args, fill: held["fillStyle"], canvas: this }),
        set: (_, name: string, value: unknown) => {
          held[name] = value;
          return true;
        },
      });
    contexts.set(this, context);
    return context;
  };
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(
    getContext as unknown as HTMLCanvasElement["getContext"],
  );
  return strokes;
}
