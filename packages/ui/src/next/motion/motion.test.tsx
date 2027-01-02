// The motion, frame by frame on a clock that the test moves (docs/design/decisions.md, D2-1): it opens,
// closes, and turns around in the middle from where it is and as fast as it goes.
import { act, render } from "@testing-library/react";
import { type ReactNode, StrictMode, useLayoutEffect, useRef, useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { drive } from "./engine";
import { springOf } from "./manner";
import { arrive, open } from "./open";
import { springAt, springFor, TIMES } from "./spring";

const FRAME = 16;

beforeEach(() => {
  vi.useFakeTimers({
    toFake: ["requestAnimationFrame", "cancelAnimationFrame", "performance"],
  });
  document.documentElement.dataset.motion = "on";
  return () => {
    // All of it ends on this clock: the loop would wait for a frame that never comes.
    frames(60);
    vi.useRealTimers();
  };
});

const frames = (many: number) => act(() => vi.advanceTimersByTime(many * FRAME));
/** Where `element` is seen across, and how well. */
const seen = (element: HTMLElement) => ({
  x: Number(/translate\((-?[\d.]+)px/.exec(element.style.transform)?.[1] ?? 0),
  opacity: Number(element.style.opacity === "" ? 1 : element.style.opacity),
});

/** Less motion is asked for, as Windows' setting says it. */
function askForLess() {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query === "(prefers-reduced-motion: reduce)",
  }));
}

describe("the spring", () => {
  it("swings 5 px past the end of a long way at most, and a short way by the user's own bounce", () => {
    const past = (far: number) => {
      const spring = springFor(TIMES.go, far);
      const places = Array.from({ length: 600 }, (_, time) => springAt(time, far, 0, spring).value);
      return -Math.min(...places);
    };

    for (const far of [20, 100, 700]) {
      expect(past(far), `${far} px`).toBeGreaterThan(0);
      expect(past(far), `${far} px`).toBeLessThanOrEqual(5.01);
    }
    expect(past(4) / 4).toBeCloseTo(0.068, 2);
  });
});

describe("something on its way", () => {
  const made = () => document.body.appendChild(document.createElement("div"));

  it("turns around where it is, with the speed it has, and ends with nothing set on it", () => {
    const box = made();
    const spring = springOf("go", 100);
    drive(box, { x: { from: 100, spring } });
    expect(seen(box).x).toBe(100);
    frames(3);
    const before = seen(box).x;
    expect(before).toBeGreaterThan(5);
    expect(before).toBeLessThan(95);

    drive(box, { x: { to: 100, spring } });

    // Not a jump, and for a moment still the old way: it has to lose its speed first.
    expect(seen(box).x).toBe(before);
    act(() => vi.advanceTimersByTime(2));
    frames(1);
    expect(seen(box).x).toBeLessThan(before);
    drive(box, { x: { spring } });
    frames(60);
    expect(box.getAttribute("style")).toBe("");
    box.remove();
  });

  it("says once that it's there, and also when it's taken off the page before", () => {
    const [box, gone] = [made(), made()];
    const after = vi.fn();
    const spring = springOf("fade");
    drive(box, { opacity: { to: 0, spring } }, after);
    drive(gone, { opacity: { to: 0, spring } }, after);
    gone.remove();
    frames(1);
    expect(after).toHaveBeenCalledOnce();

    frames(60);
    expect(after).toHaveBeenCalledTimes(2);
    expect(box.style.opacity).toBe("0");
    box.remove();
  });
});

describe("what comes into its place on the page", () => {
  it("is set down from a little above, and only fades where less motion is asked for", () => {
    const box = document.body.appendChild(document.createElement("div"));
    arrive(box);
    expect(box.style.transform).toBe("translate(0px, -6px) scale(1.035)");
    expect(box.style.opacity).toBe("0");
    frames(60);
    expect(box.getAttribute("style")).toBe("");

    askForLess();
    arrive(box);
    expect([box.style.transform, box.style.opacity]).toEqual(["", "0"]);
    box.remove();
  });
});

/** A window's three boxes, moved by `open`, in a layer. */
function Opened({ words, secret = false }: { words: string; secret?: boolean }) {
  const around = useRef<HTMLDivElement>(null);
  const shade = useRef<HTMLDivElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (around.current === null || panel.current === null) {
      return;
    }
    return open({
      around: around.current,
      panel: panel.current,
      shade: shade.current,
      control: null,
      isSecret: secret,
    });
  }, [secret]);
  return (
    <div ref={around}>
      <div ref={shade} data-testid="shade" />
      <div ref={panel} id="panel">
        {words}
      </div>
    </div>
  );
}

/** Shows `first` in a layer, and answers how to show something else there and what's seen in it. */
function show(first: ReactNode) {
  let change: (next: ReactNode) => void = () => {};
  function Layer() {
    const [now, setNow] = useState(first);
    change = setNow;
    return <div data-testid="layer">{now}</div>;
  }
  const { getByTestId } = render(
    <StrictMode>
      <Layer />
    </StrictMode>,
  );
  const panel = (around: Element) => around.lastElementChild as HTMLElement;
  const all = () => [...getByTestId("layer").children];
  return {
    to: (next: ReactNode) => act(async () => change(next)),
    /** What's open, and what's only still seen closing. */
    opened: () =>
      all()
        .filter((one) => !one.hasAttribute("data-ghost"))
        .map(panel),
    ghosts: () =>
      all()
        .filter((one) => one.hasAttribute("data-ghost"))
        .map(panel),
  };
}

const only = (panels: readonly HTMLElement[]): HTMLElement => {
  expect(panels).toHaveLength(1);
  return panels[0] as HTMLElement;
};

describe("a window", () => {
  it("is in its place within 350 ms, and then nothing of the motion is left on it", () => {
    const panel = only(show(<Opened words="Hello" />).opened());
    expect(seen(panel).opacity).toBe(0);
    expect(panel.style.transform).toContain("scale(0.9)");

    frames(Math.floor(350 / FRAME));
    expect(Math.abs(seen(panel).x)).toBeLessThan(0.5);
    expect(seen(panel).opacity).toBe(1);

    frames(30);
    expect([panel.style.transform, panel.style.opacity, panel.style.willChange]).toEqual([
      "",
      "",
      "",
    ]);
  });

  it("closed in the middle, goes back from where it is, as something that's only seen", async () => {
    const shown = show(<Opened words="Hello" />);
    frames(3);
    const before = seen(only(shown.opened()));
    expect(before.opacity).toBeGreaterThan(0.1);
    expect(before.opacity).toBeLessThan(0.9);

    await shown.to(null);

    expect(shown.opened()).toEqual([]);
    const ghost = only(shown.ghosts());
    expect(seen(ghost)).toEqual(before);
    expect(ghost.parentElement?.getAttribute("aria-hidden")).toBe("true");
    expect(ghost.parentElement?.inert).toBe(true);
    // No label and no choice of it counts beside the next one's.
    expect(ghost.id).toBe("");
    frames(30);
    expect(shown.ghosts()).toEqual([]);
  });

  it("opened again while it closes, goes on from there", async () => {
    const shown = show(<Opened words="Hello" />);
    frames(60);
    await shown.to(null);
    frames(3);
    const before = seen(only(shown.ghosts()));
    expect(before.opacity).toBeLessThan(0.9);

    await shown.to(<Opened key="again" words="Hello" />);

    expect(shown.ghosts()).toEqual([]);
    expect(seen(only(shown.opened()))).toEqual(before);
    frames(60);
    expect(seen(only(shown.opened()))).toEqual({ x: 0, opacity: 1 });
  });

  it("in another's place, fades in over it, and the shade stays", async () => {
    const shown = show(<Opened key="first" words="First" />);
    frames(60);

    await shown.to(<Opened key="next" words="Next" />);
    frames(2);

    const [next, ghost] = [only(shown.opened()), only(shown.ghosts())];
    expect([next.textContent, ghost.textContent]).toEqual(["Next", "First"]);
    expect([next.style.transform, ghost.style.transform]).toEqual(["", ""]);
    expect(seen(next).opacity).toBeGreaterThan(0);
    expect(seen(ghost).opacity).toBeLessThan(1);
    expect((next.previousElementSibling as HTMLElement).style.opacity).toBe("");
    expect((ghost.previousElementSibling as HTMLElement).style.visibility).toBe("hidden");
    frames(30);
    expect(shown.ghosts()).toEqual([]);
  });

  it("with a secret, is gone in the moment it's closed", async () => {
    const shown = show(<Opened words="EXAMPLE1" secret />);
    frames(60);

    await shown.to(null);

    expect(shown.ghosts()).toEqual([]);
    expect(document.body.textContent).not.toContain("EXAMPLE1");
  });

  it("only fades where less motion is asked for", async () => {
    askForLess();
    const shown = show(<Opened words="Hello" />);
    frames(3);
    const panel = only(shown.opened());
    expect(panel.style.transform).toBe("");
    expect(seen(panel).opacity).toBeGreaterThan(0);
    expect(seen(panel).opacity).toBeLessThan(1);

    await shown.to(null);
    frames(3);
    expect(only(shown.ghosts()).style.transform).toBe("");
    frames(30);
    expect(shown.ghosts()).toEqual([]);
  });

  it("does nothing of it while the motion is off", async () => {
    document.documentElement.dataset.motion = "off";
    const shown = show(<Opened words="Hello" />);
    expect(only(shown.opened()).getAttribute("style")).toBeNull();

    await shown.to(null);

    expect([...shown.opened(), ...shown.ghosts()]).toEqual([]);
  });
});
