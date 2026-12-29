// The live view's stream, as every option has it: whether it's asked for at all, why it isn't there and what
// helps, and what time it shows. It begins when its room is opened and ends when that's left (D4-8), and below
// Manage nobody asks for it (D4-10).
import { useEffect, useRef, useState } from "react";
import { whoGives } from "../d4/told";
import { useManages } from "../frame/rights";
import { useViewSwitches } from "../frame/view";
import { useAppWindow } from "../frame/window";
import { isOnline } from "../shared/bot/state";
import { useTextures } from "../shared/pictures/Pixels";
import { isLost } from "../shared/world/facts";
import type { Bot } from "../shared/world/types";
import { LAGS_FOR } from "../shared/world/viewing";
import { useWorld } from "../shared/world/world";
import { type Scene, sceneAt } from "./land/beings";

/** Why there's no view now. */
export type Refusal =
  | "needs"
  | "fleet"
  | "offline"
  | "mine"
  | "theirs"
  | "old"
  | "changing"
  | "own"
  | "full";

export interface Words {
  /** What it is, in a sentence. */
  says: string;
  /** What helps, or when it's over. */
  helps: string;
}

export interface Stream {
  refusal: Refusal | null;
  words: Words | null;
  /** Asks for it once more; null where that's no help. */
  again: (() => void) | null;
  /** While it's on its way: what's said meanwhile. */
  starting: string | null;
  isBehind: boolean;
  /** This PC draws slowly: less far and fewer pictures. */
  isSlow: boolean;
  /** This PC can't draw it at all, as the tuning panel says. */
  isUndrawable: boolean;
  /** Whether it's drawn with the person's own Minecraft's textures. */
  hasTextures: boolean;
  /** Chunks each way that are asked for, the ones of them that are drawn in 3D, and pictures a second. */
  asked: number;
  reach: number;
  rate: number;
  /** What there's to see right now, asked for by each picture; null while there's no stream. */
  scene: () => Scene | null;
}

/** So long the first chunks are on their way, in real seconds. */
const COMES_AFTER = 1.2;
/** The view lags by as much as this once it has fallen behind. */
const LAG = 3;
/** It's said a little longer than it's so: never "Live" over a picture that isn't yet. */
const HOLDS = 0.5;
const RATE = { well: 30, slowly: 8 };

function useRefusal(bot: Bot): Refusal | null {
  const { world } = useWorld();
  const manages = useManages()(bot);
  const { full, watch } = useViewSwitches();
  const { view } = world;
  if (!manages) {
    return "needs";
  }
  if (isLost(world) || view === null) {
    return "fleet";
  }
  if (!isOnline(bot)) {
    return "offline";
  }
  if (bot.state === "taken") {
    if (bot.playedBy === undefined) {
      return "mine";
    }
    if (watch === "no") {
      return "theirs";
    }
  }
  if (view.isOld) {
    return "old";
  }
  if (view.changingUntil !== null) {
    return "changing";
  }
  if (view.ownUntil !== null) {
    return "own";
  }
  return view.fullUntil !== null && (full === "again" || world.life.now < view.fullUntil)
    ? "full"
    : null;
}

function wordsOf(refusal: Refusal, bot: Bot, starts: boolean): Words {
  const { name, playedBy: by = "Somebody" } = bot;
  switch (refusal) {
    case "needs":
      return { says: "To see its live view you need Manage.", helps: whoGives(bot, "Manage") };
    case "fleet":
      return {
        says: "There's no connection to the fleet.",
        helps: "The view comes back by itself once there is one.",
      };
    case "offline":
      return {
        says: `${name} isn't online, so there's nothing to see.`,
        helps:
          bot.state === "stopped" || bot.state === "stopping"
            ? "Start it, and the view starts with it."
            : "The view starts by itself once it is.",
      };
    case "mine":
      return {
        says: `You're playing as ${name}.`,
        helps: "What it sees is in your own Minecraft. The view is back once you give it back.",
      };
    case "theirs":
      return {
        says: `${by} plays as ${name}, so its view is off.`,
        helps: `It's back once ${by} gives ${name} back, or you take it back.`,
      };
    case "old":
      return {
        says: `The machine ${name} runs on is too old for the live view.`,
        helps: "An admin has to update it. The bot goes on with its job.",
      };
    case "changing":
      return { says: `${name} is changing worlds.`, helps: "The view goes on in a moment." };
    case "own":
      return {
        says: "Another window of yours uses all the views you can have at once.",
        helps: "Leave a live view there, then try again.",
      };
    case "full":
      return {
        says: "2 others are watching bots on this machine.",
        helps: starts ? "You're next: the view starts by itself." : "Try again in a moment.",
      };
  }
}

export function useStream(bot: Bot): Stream {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const { pc, pictures, reach, full } = useViewSwitches();
  const textures = useTextures();
  const { view, life } = world;
  const refusal = useRefusal(bot);
  const starts = full === "line";
  // It's asked for again after every pause, whatever ended it.
  const key = `${bot.name} ${refusal === null} ${view?.backAt ?? ""}`;
  const [begun, setBegun] = useState({ key, at: life.now, isBack: false });
  if (begun.key !== key) {
    setBegun({
      key,
      at: life.now,
      isBack: view?.backAt != null && !begun.key.endsWith(` ${view.backAt}`),
    });
  }
  // The world's clock moves twice a second; between two of its steps the picture goes on by itself.
  const step = useRef({ world, at: performance.now() });
  if (step.current.world.life.now !== life.now) {
    step.current = { world, at: performance.now() };
  }
  step.current.world = world;
  const isRefused = refusal !== null;
  // What was used up before this room was opened, or before the switch said that it waits in a line.
  const isFreeAgain =
    (view?.fullUntil != null && life.now >= view.fullUntil && starts) ||
    (view?.ownUntil != null && life.now >= view.ownUntil && starts);
  useEffect(() => {
    if (isFreeAgain) {
      act({ type: "view", step: { do: "try-again" } });
    }
  }, [isFreeAgain, act]);
  useEffect(() => {
    act({ type: "view", step: { do: "try-again" } });
  }, [act]);
  const until = refusal === "own" ? view?.ownUntil : refusal === "full" ? view?.fullUntil : null;
  return {
    refusal,
    words: refusal === null ? null : wordsOf(refusal, bot, starts),
    again:
      refusal !== "own" && (refusal !== "full" || starts)
        ? null
        : () => {
            if (until != null && life.now < until) {
              note(
                refusal === "own"
                  ? "The other window still uses them."
                  : "The others are still watching. Try again in a moment.",
              );
            } else {
              act({ type: "view", step: { do: "try-again" } });
            }
          },
    starting:
      isRefused || life.now - begun.at >= COMES_AFTER
        ? null
        : begun.isBack
          ? "This window was in the background, so the view had stopped. Getting it again…"
          : `Getting ${bot.name}'s view…`,
    isBehind: !isRefused && view?.behindUntil != null && life.now < view.behindUntil + HOLDS,
    isSlow: pc === "slowly",
    isUndrawable: pc === "not",
    hasTextures: textures && pictures === "textures",
    asked: Number(reach),
    reach: pc === "slowly" ? 1 : Number(reach),
    rate: pc === "slowly" ? RATE.slowly : RATE.well,
    scene: () => {
      const { world: now, at } = step.current;
      if (isRefused) {
        return null;
      }
      const time = now.life.now + Math.min(0.6, (performance.now() - at) / 1_000);
      const until = now.view?.behindUntil ?? null;
      // At first nothing new comes, then it goes on, late.
      const lag = until === null || time >= until ? 0 : Math.min(LAG, time - (until - LAGS_FOR));
      return sceneAt(now, time, lag);
    },
  };
}
