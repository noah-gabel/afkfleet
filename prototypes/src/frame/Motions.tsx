// The tuning panel's "Motions": each one with a button that makes it happen in the app as it stands. It
// presses the app's own controls or changes the fake world, so what's seen is the real thing and never a
// demonstration beside it. Where the app shows nothing to do it with, it says what to open.
import { PlayIcon, Undo2Icon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { mannerOf, STYLES } from "../shared/motion/styles";
import type { Shown } from "../shared/world/show";
import { useWorld } from "../shared/world/world";
import { BarButton } from "./BarButton";

/** How long something stays as it is before it goes back, beyond the motion's own time. */
const HOLD = 700;

const app = () => document.querySelector<HTMLElement>('[data-slot="app-window"]');

/** The first control the person can see that `selector` names, not under a sheet and not a ghost. */
function control(...selectors: readonly string[]): HTMLElement | null {
  for (const selector of selectors) {
    for (const one of app()?.querySelectorAll<HTMLElement>(selector) ?? []) {
      const { width, top, bottom } = one.getBoundingClientRect();
      const frame = app()?.getBoundingClientRect();
      const isSeen = frame !== undefined && width > 0 && bottom > frame.top && top < frame.bottom;
      if (isSeen && one.closest("[inert]") === null && one.ariaDisabled !== "true") {
        return one;
      }
    }
  }
  return null;
}

/** How long a sheet, or whatever else goes somewhere, takes in the app now until it's at rest, in milliseconds. */
function goes(): number {
  const window = app();
  if (window === null) {
    return 0;
  }
  const { id, beat } = mannerOf(window);
  return beat(STYLES[id].times.go * 2.5);
}

const SHEETS = [
  '[data-name="change-job"]',
  '[data-name="change-template"]',
  '[data-name="add-line"]',
  '[data-name="add-bot"]',
  '[data-name="sign-in-button"]',
];
const CLOSE = '[role="dialog"][aria-modal] button[aria-label="Close"]';

interface Motion {
  name: string;
  /** What it means, in a few words. */
  says: string;
  play: () => string | null;
  /** The same, turned around half way. */
  turn?: () => string | null;
}

export function Motions({ slow, onSlow }: { slow: number; onSlow: (slow: number) => void }) {
  const { world, act } = useWorld();
  const [missing, setMissing] = useState<{ name: string; why: string } | null>(null);
  const timers = useRef<number[]>([]);
  useEffect(() => () => timers.current.forEach(window.clearTimeout), []);
  const later = (after: number, then: () => void) => {
    timers.current.push(window.setTimeout(then, after));
  };

  /** Presses `selectors`' first control, and `back` after `wait`. */
  const press = (selectors: readonly string[], back: readonly string[] | null, wait: number) => {
    const first = control(...selectors);
    if (first === null) {
      return false;
    }
    first.click();
    if (back !== null) {
      later(wait, () => control(...back)?.click());
    }
    return true;
  };
  /** The bot whose page is open, or the first one online where a card shows it. */
  const inSight = (needs: string): string | null => {
    const page = app()?.querySelector('[data-name="bot-header"] h1')?.textContent ?? null;
    const isThere = app()?.querySelector(needs) != null;
    return isThere
      ? (page ?? world.bots.find((bot) => bot.state === "online")?.name ?? null)
      : null;
  };
  const show =
    (what: Shown, needs: string, otherwise: string, then: Shown | null = null) =>
    () => {
      const bot = inSight(needs);
      if (bot === null) {
        return otherwise;
      }
      act({ type: "show", what, bot });
      if (then !== null) {
        later(goes() + 2 * HOLD, () => act({ type: "show", what: then, bot }));
      }
      return null;
    };
  const reorder = () => {
    const last = world.bots.findLast(
      (bot) => bot.sharedBy === null && bot.state === "online" && !needsSignIn(bot.name),
    );
    if (last === undefined || world.bots.length < 2) {
      return "It needs two bots: be the normal user or the admin.";
    }
    act({ type: "show", what: "needs", bot: last.name });
    later(goes() + 3 * HOLD, () => act({ type: "show", what: "needs", bot: last.name }));
    return null;
  };
  const needsSignIn = (name: string) =>
    world.accounts.some((account) => account.name === name && account.state === "sign-in");

  const quick = [
    '[data-name="quick-action"][aria-label^="Check balance"]',
    '[data-name="quick-action"]',
    '[data-name="do-it-now"]',
  ];
  const noSheet = "Nothing here opens one: open the overview or a bot's page.";
  const noAction = "No quick action in sight: open the page of a bot that's online.";
  const motions: readonly Motion[] = [
    {
      name: "Grow from the source",
      says: "A sheet opens, and closes again",
      play: () => (press(SHEETS, [CLOSE], goes() + HOLD) ? null : noSheet),
      turn: () => (press(SHEETS, [CLOSE], goes() * 0.25) ? null : noSheet),
    },
    {
      name: "Grow: a menu",
      says: "The person's menu opens, and closes",
      play: () =>
        press(['[data-name="user-menu"]'], ['[data-name="user-menu"]'], goes() + HOLD)
          ? null
          : "This option has no such menu.",
    },
    {
      name: "Move, don't jump",
      says: "A bot needs you and comes first",
      play: reorder,
    },
    {
      name: "Become",
      says: "A quick action runs, in its button",
      play: () => (press(quick, null, 0) ? null : noAction),
      turn: () => {
        const button = control(...quick);
        button?.click();
        later(1_100, () => button?.click());
        return button === null ? noAction : null;
      },
    },
    {
      name: "Become: start and stop",
      says: "The first bot in sight, there and back",
      play: () =>
        press(['[data-name="power-button"]'], null, 0) ? null : "No bot to start or stop in sight.",
    },
    {
      name: "Roll",
      says: "A balance changes",
      play: show("money", '[data-name="balance"]', "No balance in sight: open the overview."),
    },
    {
      name: "The fold",
      says: "The column, and back",
      play: () =>
        press(['[data-name="column-fold"]'], ['[data-name="column-fold"]'], goes() + HOLD)
          ? null
          : "Only option E has the column, and D3.",
      turn: () =>
        press(['[data-name="column-fold"]'], ['[data-name="column-fold"]'], goes() * 0.25)
          ? null
          : "Only option E has the column, and D3.",
    },
    {
      name: "An item into its slot",
      says: "A stack comes in",
      play: show("item", '[data-name="inventory"]', "Open a bot's page: it shows its slots."),
    },
    {
      name: "An item to another slot",
      says: "A stack changes its place",
      play: show("shifted", '[data-name="inventory"]', "Open a bot's page: it shows its slots."),
    },
    {
      name: "Hearts and hunger",
      says: "A hit, and healed again",
      play: show("hurt", '[data-name="vitals"]', "No bot's hearts in sight.", "healed"),
    },
    {
      name: "Items leave",
      says: "Four stacks are sold",
      play: show("sold", '[data-name="inventory"]', "Open a bot's page: it shows its slots."),
    },
    {
      name: "Arrive and leave",
      says: "A chat line and an event come in",
      play: show("line", '[data-name="chat"]', "Open a bot's page: it has the chat."),
    },
  ];
  const run = (motion: Motion, how: () => string | null) => {
    const why = how();
    setMissing(why === null ? null : { name: motion.name, why });
  };
  return (
    <>
      <label className="flex items-center gap-2">
        <input
          type="checkbox"
          checked={slow !== 1}
          onChange={(event) => onSlow(event.target.checked ? 5 : 1)}
          className="size-4 accent-frame-muted"
        />
        Slow, 5×
      </label>
      <ul className="flex flex-col gap-2">
        {motions.map((motion) => (
          <li key={motion.name} className="flex flex-col gap-1">
            <span className="flex items-center gap-2">
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="font-semibold">{motion.name}</span>
                <span className="text-frame-muted">{motion.says}</span>
              </span>
              {motion.turn === undefined ? null : (
                <BarButton
                  title="Turn it around half way"
                  onClick={() => run(motion, motion.turn ?? motion.play)}
                >
                  <Undo2Icon aria-hidden className="size-3" />
                  <span className="sr-only">Turn around: {motion.name}</span>
                </BarButton>
              )}
              <BarButton onClick={() => run(motion, motion.play)}>
                <PlayIcon aria-hidden className="size-3" />
                Play<span className="sr-only">: {motion.name}</span>
              </BarButton>
            </span>
            {missing?.name === motion.name ? <output>{missing.why}</output> : null}
          </li>
        ))}
      </ul>
    </>
  );
}
