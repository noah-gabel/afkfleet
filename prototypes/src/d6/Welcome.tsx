// Option E (D6): the passage from the guide into the app, once, and the greeting it ends with. The guide's card
// grows into the window and dissolves; the greeting stands in the middle and goes to its place; then the column,
// the title, the start card and the rest come in the order one reads them. The app is there from the beginning,
// laid out as it stays, so nothing changes its place once it can be pressed. Any press or key ends it at once.
// With less motion the finished screen fades in.
import { PlusIcon } from "lucide-react";
import { type ReactNode, useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import { displace, drive, type Goal, release } from "../shared/motion/engine";
import { mannerOf } from "../shared/motion/styles";
import { useShell } from "../shared/shell";
import { Button } from "../shared/ui";
import { useWorld } from "../shared/world/world";
import { NextCard } from "./NextCard";
import { PassageContext } from "./Stages";

/** When each part begins, in ms at speed 1. */
const WHEN = {
  /** The guide's card has grown, and goes. */
  cardGoes: 260,
  greeting: 120,
  /** The greeting was read, and goes to its place. */
  greetingGoes: 640,
  column: 760,
  /** The first part beside the column; each one after it comes `next` later. */
  parts: 840,
  next: 80,
} as const;
/** It's over by then, whatever the browser did meanwhile. */
const OVER = 2_600;
/** How much larger the greeting is while it stands alone, and how far the column comes, in pixels. */
const LARGE = 1.5;
const FROM_THE_EDGE = -28;

const part = (root: HTMLElement, name: string) =>
  root.querySelector<HTMLElement>(`[data-name="${name}"]`);

/** What stands beside the column, from top to bottom, without the greeting itself. */
function partsOf(root: HTMLElement): HTMLElement[] {
  const greeting = part(root, "greeting");
  return [...(root.querySelector("main")?.firstElementChild?.children ?? [])].flatMap((one) =>
    one === greeting
      ? [...one.querySelectorAll<HTMLElement>("p, button")]
      : one instanceof HTMLElement
        ? [one]
        : [],
  );
}

/** Starts the passage; the answer ends it, and leaves what it goes to. */
function pass(
  root: HTMLElement,
  window: HTMLElement,
  from: DOMRect | null,
  onEnd: () => void,
): () => void {
  const manner = mannerOf(root);
  const beat = (ms: number) => manner.beat(ms);
  const fades = (wait: number): Goal => ({
    from: 0,
    spring: manner.spring("fade", 1.6),
    wait: beat(wait),
  });
  const whole = root.getBoundingClientRect();
  const moved: HTMLElement[] = [window];
  if (from !== null) {
    // The window is the guide's card at first, and goes where the app's edges are.
    displace(window, {
      x: from.left + from.width / 2 - (whole.left + whole.width / 2),
      y: from.top + from.height / 2 - (whole.top + whole.height / 2),
      wide: from.width / whole.width,
      tall: from.height / whole.height,
    });
    const goal = { spring: manner.spring("room", 3) };
    drive(window, { x: goal, y: goal, scaleX: goal, scaleY: goal });
  }
  drive(window, {
    opacity: { to: 0, spring: manner.spring("fade", 2), wait: beat(WHEN.cardGoes) },
  });

  const greeting = root.querySelector<HTMLElement>('[data-motion="welcome-greeting"]');
  if (greeting !== null) {
    const place = greeting.getBoundingClientRect();
    const goes = {
      spring: manner.spring("go", 2.5, whole.height / 2),
      wait: beat(WHEN.greetingGoes),
    };
    moved.push(greeting);
    drive(greeting, {
      opacity: fades(WHEN.greeting),
      x: { ...goes, from: whole.left + whole.width / 2 - (place.left + place.width / 2) },
      y: { ...goes, from: whole.top + whole.height / 2 - (place.top + place.height / 2) },
      scaleX: { ...goes, from: LARGE },
      scaleY: { ...goes, from: LARGE },
    });
  }
  const column = part(root, "column");
  if (column !== null) {
    moved.push(column);
    const spring = manner.spring("go", 2, -FROM_THE_EDGE);
    drive(column, {
      opacity: fades(WHEN.column),
      x: { from: FROM_THE_EDGE, spring, wait: beat(WHEN.column) },
    });
  }
  const parts = partsOf(root);
  for (const [nth, one] of parts.entries()) {
    const at = WHEN.parts + nth * WHEN.next;
    const spring = manner.spring("go", 1.6);
    moved.push(one);
    drive(
      one,
      { opacity: fades(at), y: { from: -8, spring, wait: beat(at) } },
      nth === parts.length - 1 ? onEnd : null,
    );
  }
  const timer = globalThis.setTimeout(onEnd, beat(OVER));
  return () => {
    globalThis.clearTimeout(timer);
    for (const one of moved) {
      release(one);
    }
  };
}

/** The app behind the guide. */
export function Welcome({ children }: { children: ReactNode }) {
  const { world, act } = useWorld();
  const passage = useContext(PassageContext);
  const root = useRef<HTMLDivElement>(null);
  const card = useRef<HTMLSpanElement>(null);
  const [plays, setPlays] = useState(world.setup?.welcome === "plays");
  useLayoutEffect(() => {
    const [app, window] = [root.current, card.current];
    if (!plays || app === null || window === null) {
      return;
    }
    if (mannerOf(app).reduced) {
      drive(app, { opacity: { from: 0, spring: mannerOf(app).spring("fade") } });
      setPlays(false);
      return;
    }
    return pass(app, window, passage?.card ?? null, () => setPlays(false));
  }, [plays, passage]);
  useStop(plays, () => setPlays(false));
  // It stands: the greeting is read out, and the Tab key goes on to the start card.
  const isDue = world.setup?.welcome === "plays";
  useEffect(() => {
    if (!plays && isDue) {
      act({ type: "setup", step: { do: "welcome", is: "stands" } });
      root.current
        ?.querySelector<HTMLElement>('[data-motion="welcome-greeting"]')
        ?.focus({ preventScroll: true });
    }
  }, [plays, isDue, act]);
  return (
    <div
      ref={root}
      data-name="main-window"
      data-passage={plays || undefined}
      className="relative isolate h-full"
    >
      {plays ? (
        <span
          ref={card}
          aria-hidden="true"
          data-name="welcome-window"
          data-motion="welcome-window"
          className="absolute inset-0 -z-10 m-0! surface-sheet"
        />
      ) : null}
      <div inert={plays} className="h-full">
        {children}
      </div>
    </div>
  );
}

/** While it plays, any press and any key ends it, and does nothing else. */
function useStop(plays: boolean, onStop: () => void) {
  const stop = useRef(onStop);
  stop.current = onStop;
  useEffect(() => {
    if (!plays) {
      return;
    }
    const press = ({ target }: PointerEvent) => {
      stop.current();
      // The focus is on the greeting now, and the press doesn't take it away again.
      if (target instanceof Element && target.closest('[data-name="main-window"]') !== null) {
        const keep = (event: MouseEvent) => event.preventDefault();
        window.addEventListener("mousedown", keep, { capture: true, once: true });
      }
    };
    const key = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      // The key that opened the app is still held down: that isn't another one.
      if (!event.repeat) {
        stop.current();
      }
    };
    window.addEventListener("pointerdown", press, true);
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("pointerdown", press, true);
      window.removeEventListener("keydown", key, true);
    };
  }, [plays]);
}

/** Whether the overview greets its person: for the one visit the guide led to. It's the screen's title then. */
export function useGreets(): boolean {
  const welcome = useWorld().world.setup?.welcome;
  const [isShown] = useState(welcome === "plays");
  return isShown && welcome !== "over";
}

/** What the overview opens with: the greeting, and the start card. */
export function StartHome() {
  const greets = useGreets();
  return (
    <>
      {greets ? <Greeting /> : null}
      <NextCard />
    </>
  );
}

function Greeting() {
  const { world } = useWorld();
  const { openLink } = useShell();
  const { me, setup } = world;
  // As it was when the guide ended: a first bot that comes while it stands changes nothing about it.
  const [wasBack] = useState(world.bots.length > 0);
  const [isLeft] = useState((setup?.guide.later.length ?? 0) > 0);
  return (
    <div data-name="greeting" className="relative flex flex-col items-start gap-0.5">
      <h1 tabIndex={-1} data-motion="welcome-greeting" className="relative z-10 type-hero">
        {wasBack ? "Welcome back" : "Welcome"}, {me}
      </h1>
      {world.bots.length === 0 ? null : (
        <Button
          data-name="add-bot"
          variant="outline"
          onClick={openLink}
          className="absolute top-1 right-0"
        >
          <PlusIcon aria-hidden />
          Add a bot
        </Button>
      )}
      <p className="text-muted-foreground">
        {wasBack ? "Your bots are where you left them." : "This is where your bots live."}
        {isLeft
          ? " What you left for later is under your name at the bottom left, in “This PC”."
          : null}
      </p>
    </div>
  );
}
