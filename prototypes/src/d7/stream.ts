// The live view's stream, as every option has it: whether it's asked for at all, why it isn't there and what
// helps, and what time it shows. It begins when its room is opened and ends when that's left (D4-8), and below
// Manage nobody asks for it (D4-10). A view nobody touches asks whether somebody's there, and ends: a machine
// can send only a few.
import { useCallback, useEffect, useRef, useState } from "react";
import { whoGives } from "../d4/told";
import { useManages } from "../frame/rights";
import { useViewSwitches } from "../frame/view";
import { useAppWindow } from "../frame/window";
import { isOnline } from "../shared/bot/state";
import { useTextures } from "../shared/pictures/Pixels";
import { isLost } from "../shared/world/facts";
import type { Bot } from "../shared/world/types";
import { isNotYet, LAGS_FOR } from "../shared/world/viewing";
import { useWorld } from "../shared/world/world";
import { type Scene, sceneAt } from "./land/beings";
import { MACHINE } from "./words";

/** Why there's no view now. */
export type Refusal =
  | "not-yet"
  | "needs"
  | "fleet"
  | "offline"
  | "mine"
  | "theirs"
  | "old"
  | "changing"
  | "elsewhere"
  | "stopped"
  | "full";

export interface Words {
  /** What it is, in a sentence. */
  says: string;
  /** What helps, or when it's over. */
  helps?: string;
}

/** What a person can press where there's no view, and what that button says. */
export interface Again {
  says: string;
  press: () => void;
}

export interface Stream {
  refusal: Refusal | null;
  /** Nobody asks for it at all: the room has a sentence, and no place for a picture. */
  isShut: boolean;
  words: Words | null;
  /** Asks for it once more; null where that's no help. */
  again: Again | null;
  /** While it's on its way: what's said meanwhile. */
  starting: string | null;
  isBehind: boolean;
  /** Since so many seconds nothing has come, in tens; null while something does. */
  silentFor: number | null;
  /** Nobody has touched it for a while: it's asked whether somebody's there, and the answer is this press. */
  asks: (() => void) | null;
  /** This PC draws slowly: less far and fewer pictures. */
  isSlow: boolean;
  /** This PC can't draw it at all, as the tuning panel says. */
  isUndrawable: boolean;
  /** How often this PC has lost the drawing, and whether it can't be drawn again the last time. */
  lost: { times: number; isForGood: boolean };
  /** It turned out that this PC can't draw it. */
  fails: () => void;
  /** Whether it's drawn with the person's own Minecraft's textures. */
  hasTextures: boolean;
  /** Players the game hides are in it. */
  showsHidden: boolean;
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
/** A stream has a sign of life in it every few seconds: after so many without one it's silent. */
const SILENT_AFTER = 10;
/** Somebody's touch is told to the world at most this often, in milliseconds. */
const TELLS = 4_000;
const RATE = { well: 30, slowly: 8 };

function useRefusal(bot: Bot): Refusal | null {
  const { world } = useWorld();
  const manages = useManages()(bot);
  const { full, watch } = useViewSwitches();
  const { view } = world;
  if (isNotYet(bot, view)) {
    // Before the right: "Manage" wouldn't help.
    return "not-yet";
  }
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
  if (view.isElsewhere) {
    return "elsewhere";
  }
  if (view.isStopped) {
    return "stopped";
  }
  return view.fullUntil !== null && (full === "again" || world.life.now < view.fullUntil)
    ? "full"
    : null;
}

function wordsOf(refusal: Refusal, bot: Bot, starts: boolean): Words {
  const { name, playedBy: by = "Somebody" } = bot;
  switch (refusal) {
    case "not-yet":
      return { says: "A Bedrock bot has no live view in this version." };
    case "needs":
      return {
        says: "The live view shows where a bot stands and who's near it, so it takes the right “Manage”.",
        helps: whoGives(bot, "Manage"),
      };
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
        says: `${name}'s machine is too old for the live view. An admin has to update it.`,
        helps: `${MACHINE(name)} The bot itself isn't held up by that.`,
      };
    case "changing":
      return { says: `${name} is changing worlds.`, helps: "The view goes on in a moment." };
    case "elsewhere":
      return { says: "Your live view is open on another PC." };
    case "stopped":
      return { says: "The view was stopped to leave room for others." };
    case "full":
      return {
        says: `${name}'s machine can't send another live view right now.`,
        helps: starts ? "You're next: the view starts by itself." : MACHINE(name),
      };
  }
}

/** Tells the world that somebody's there, now and then, as long as they do something in the app's window. */
function useTouched(isOn: boolean) {
  const { act } = useWorld();
  const { layer } = useAppWindow();
  useEffect(() => {
    const app = layer?.parentElement;
    if (!isOn || app == null) {
      return;
    }
    let last = Number.NEGATIVE_INFINITY;
    const touched = () => {
      if (performance.now() - last > TELLS) {
        last = performance.now();
        act({ type: "view", step: { do: "touched" } });
      }
    };
    const kinds = ["pointermove", "pointerdown", "wheel", "keydown"] as const;
    for (const kind of kinds) {
      app.addEventListener(kind, touched, { passive: true, capture: true });
    }
    return () => {
      for (const kind of kinds) {
        app.removeEventListener(kind, touched, { capture: true });
      }
    };
  }, [isOn, layer, act]);
}

export function useStream(bot: Bot): Stream {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const { pc, pictures, reach, full, hidden, background } = useViewSwitches();
  const textures = useTextures();
  const { view, life } = world;
  const refusal = useRefusal(bot);
  const starts = full === "line";
  // It's asked for again after every pause, whatever ended it; with the switch, the background is none.
  const backAt = background === "pauses" ? (view?.backAt ?? null) : null;
  const key = `${bot.name} ${refusal === null} ${backAt ?? ""}`;
  const [begun, setBegun] = useState({ key, at: life.now, isBack: false });
  const [hasFailed, setFailed] = useState(false);
  const fails = useCallback(() => setFailed(true), []);
  if (begun.key !== key) {
    setFailed(false);
    setBegun({
      key,
      at: life.now,
      isBack: backAt !== null && !begun.key.endsWith(` ${backAt}`),
    });
  }
  // The world's clock moves twice a second; between two of its steps the picture goes on by itself.
  const step = useRef({ world, at: performance.now() });
  if (step.current.world.life.now !== life.now) {
    step.current = { world, at: performance.now() };
  }
  step.current.world = world;
  const isRefused = refusal !== null;
  const isShut = refusal === "needs" || refusal === "not-yet";
  // It's open for as long as its room is, and only for who may see it.
  useEffect(() => {
    if (isShut) {
      return;
    }
    act({ type: "view", step: { do: "open", is: true } });
    return () => act({ type: "view", step: { do: "open", is: false } });
  }, [isShut, act]);
  useTouched(refusal === null);
  // What was used up before this room was opened, or before the switch said that it waits in a line.
  const isFreeAgain = view?.fullUntil != null && life.now >= view.fullUntil && starts;
  useEffect(() => {
    if (isFreeAgain) {
      act({ type: "view", step: { do: "try-again" } });
    }
  }, [isFreeAgain, act]);
  useEffect(() => {
    act({ type: "view", step: { do: "try-again" } });
  }, [act]);
  const watchAgain = useCallback(() => act({ type: "view", step: { do: "watch-again" } }), [act]);
  const silent =
    isRefused || view?.silentSince == null ? 0 : Math.floor(life.now - view.silentSince);
  return {
    refusal,
    isShut,
    words: refusal === null ? null : wordsOf(refusal, bot, starts),
    again:
      refusal === "elsewhere"
        ? {
            says: "Use it here instead",
            press: () => act({ type: "view", step: { do: "use-here" } }),
          }
        : refusal === "stopped"
          ? { says: "Start it again", press: watchAgain }
          : refusal === "full" && !starts
            ? {
                says: "Try again",
                press: () => {
                  if (view?.fullUntil != null && life.now < view.fullUntil) {
                    note(`${bot.name}'s machine still can't send another. Try again in a moment.`);
                  } else {
                    act({ type: "view", step: { do: "try-again" } });
                  }
                },
              }
            : null,
    starting:
      isRefused || life.now - begun.at >= COMES_AFTER
        ? null
        : begun.isBack
          ? "This window was in the background, so the view had stopped. Getting it again…"
          : `Getting ${bot.name}'s view…`,
    isBehind: !isRefused && view?.behindUntil != null && life.now < view.behindUntil + HOLDS,
    silentFor: silent >= SILENT_AFTER ? silent - (silent % SILENT_AFTER) : null,
    asks: isRefused || view?.asksSince == null ? null : watchAgain,
    isSlow: pc === "slowly",
    isUndrawable: pc === "not" || hasFailed,
    fails,
    lost: view?.lost ?? { times: 0, isForGood: false },
    hasTextures: textures && pictures === "textures",
    showsHidden: hidden === "shown",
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
      const silence = now.view?.silentSince ?? null;
      const lag =
        silence !== null
          ? // Nothing comes: the last picture stands there.
            Math.max(0, time - silence)
          : // At first nothing new comes, then it goes on, late.
            until === null || time >= until
            ? 0
            : Math.min(LAG, time - (until - LAGS_FOR));
      return sceneAt(now, time, lag, hidden === "shown", Number(reach) * 16);
    },
  };
}
