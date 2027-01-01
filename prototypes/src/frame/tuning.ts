// How the running app moves and looks, as the tuning panel sets it: a few numbers that become CSS
// variables on the app window (tokens.css says what reads them). Nothing in the app knows a time or a
// curve of its own. What the look starts from is in looks.ts.
import type { CSSProperties } from "react";
import { PULL, settlesAt, springAt } from "../shared/motion/spring";
import { TIMES } from "../shared/motion/styles";
import { designed } from "./looks";

export type Tint = "cool" | "neutral" | "warm";

/** Everything the panel sets but the theme: the bar's too. */
export interface Tuning {
  /** How long a motion takes, as a factor on its designed time. */
  speed: number;
  /** 0 doesn't swing; above it a spring swings past its end. */
  bounce: number;
  /** How hard the spring pulls: a factor. */
  stiffness: number;
  /** The room around things: a factor. */
  spacing: number;
  /** The type's size: a factor on today's app, whose text is 14 px. */
  type: number;
  /** A control's corners, in pixels. Cards and sheets have theirs in proportion to it. */
  radius: number;
  /** The shadows: 0 is none, 1 as designed. */
  shadow: number;
  /** The blur behind a sheet, in pixels. */
  blur: number;
  /** How strong a state's colour is: 1 as designed. */
  state: number;
  /** The accent's hue in degrees (oklch). */
  hue: number;
  tint: Tint;
  reduceMotion: boolean;
}

export type Slider = Exclude<keyof Tuning, "tint" | "reduceMotion">;
export const RANGES: Record<Slider, { min: number; max: number; step: number }> = {
  speed: { min: 0.25, max: 3, step: 0.05 },
  bounce: { min: 0, max: 0.6, step: 0.05 },
  stiffness: { min: 0.5, max: 2, step: 0.05 },
  spacing: { min: 0.75, max: 1.35, step: 0.05 },
  type: { min: 0.85, max: 1.3, step: 0.01 },
  radius: { min: 0, max: 16, step: 1 },
  shadow: { min: 0, max: 2, step: 0.1 },
  blur: { min: 0, max: 20, step: 1 },
  // Above 1.75 the words fall below AA on their own tinted ground.
  state: { min: 0, max: 1.75, step: 0.05 },
  hue: { min: 0, max: 359, step: 1 },
};
export const TINTS: readonly { value: Tint; label: string }[] = [
  { value: "cool", label: "Cool" },
  { value: "neutral", label: "Neutral" },
  { value: "warm", label: "Warm" },
];

const isSlider = (key: string): key is Slider => Object.hasOwn(RANGES, key);
const isTint = (value: unknown): value is Tint => TINTS.some((one) => one.value === value);

/** `value` inside its slider's range. */
function inRange(of: Slider, value: number): number {
  const { min, max } = RANGES[of];
  return Math.min(max, Math.max(min, value));
}

/** The settings of `text` from the hash that aren't understood, or lie outside their slider's range. */
export function unreadTuning(text: string): readonly string[] {
  return text.split(",").filter((part) => {
    const [key = "", raw = ""] = part.split(":");
    return !(
      (key === "tint" && isTint(raw)) ||
      (key === "reduceMotion" && ["true", "false"].includes(raw)) ||
      (isSlider(key) && raw !== "" && inRange(key, Number(raw)) === Number(raw))
    );
  });
}

/** What `text` from the hash sets (`speed:1.5,tint:warm`), over the designed values. */
export function parseTuning(text: string | null): Tuning {
  let tuning = designed();
  for (const part of (text ?? "").split(",")) {
    const [key = "", raw = ""] = part.split(":");
    if (key === "tint" && isTint(raw)) {
      tuning = { ...tuning, tint: raw };
    } else if (key === "reduceMotion") {
      tuning = { ...tuning, reduceMotion: raw === "true" };
    } else if (isSlider(key) && raw !== "" && Number.isFinite(Number(raw))) {
      tuning = { ...tuning, [key]: inRange(key, Number(raw)) };
    }
  }
  return tuning;
}

/** What the person changed, for the hash: the values that aren't the designed ones. */
export function formatTuning(tuning: Tuning): string {
  const start = designed();
  return Object.entries(tuning)
    .filter(([key, value]) => value !== start[key as keyof Tuning])
    .map(([key, value]) => `${key}:${value}`)
    .join(",");
}

export interface Easing {
  /** A CSS easing function. */
  css: string;
  /** How long it takes until it stands still, as a factor on a motion's time. */
  stretch: number;
  /** The curve's points, for a drawing. */
  points: readonly number[];
}

const SAMPLES = 40;

/**
 * The spring as a curve, for what the stylesheet moves by itself: a switch's knob, a chevron. The same
 * spring as everything else's (styles.ts), all the way until it stands still.
 */
export function easingOf({ bounce, stiffness }: Pick<Tuning, "bounce" | "stiffness">): Easing {
  const damping = 1 - bounce;
  const end = settlesAt(damping);
  const points = Array.from({ length: SAMPLES + 1 }, (_, at) =>
    at === SAMPLES ? 1 : 1 - springAt((end * at) / SAMPLES, 1, 0, { pull: 1, damping }).value,
  );
  return {
    css: `linear(${points.map((point) => Number(point.toFixed(4))).join(", ")})`,
    stretch: end / (PULL * stiffness),
    points,
  };
}

/** The attributes that put `tuning` on the app window. `slow`: how many times slower everything moves. */
export function tuned(tuning: Tuning, slow: number) {
  const { hue, tint } = designed();
  const { css, stretch } = easingOf(tuning);
  const pace = tuning.speed * slow;
  const variables: Record<string, string> = {
    "--motion-pace": String(pace),
    "--motion-pull": String(tuning.stiffness),
    "--motion-bounce": String(tuning.bounce),
    "--time-knob": `${Math.round(TIMES.room * pace * stretch)}ms`,
    "--time-fade": `${Math.round(140 * pace)}ms`,
    "--ease-move": css,
    "--room": String(tuning.spacing),
    "--type": String(tuning.type),
    "--corner": `${tuning.radius}px`,
    "--shadow": String(tuning.shadow),
    "--state": String(tuning.state),
    "--behind": tuning.blur === 0 ? "none" : `blur(${tuning.blur}px)`,
    // Without blur the page behind a sheet is darker instead.
    ...(tuning.blur === 0 ? { "--behind-ground": "var(--scrim-plain)" } : {}),
    "--tune-hue": String(tuning.hue),
  };
  return {
    style: variables as CSSProperties,
    "data-look": "",
    "data-moves": "",
    ...(tuning.reduceMotion ? { "data-motion": "reduce" } : {}),
    ...(tuning.hue === hue ? {} : { "data-hue": "tuned" }),
    ...(tuning.tint === tint ? {} : { "data-tint": tuning.tint }),
    ...(tuning.state < 1 ? { "data-states": "quieter" } : {}),
  };
}

/** The settings as one line of JSON to hand on, every value in it. */
export const writeSettings = (theme: string, tuning: Tuning): string =>
  JSON.stringify({ theme, ...tuning });

/**
 * What a settings text says, or null if it's none. A number it leaves out or that makes no sense is the designed
 * one; `skipped` names what wasn't understood.
 */
export function readSettings(
  text: string,
): { theme: unknown; tuning: Tuning; skipped: string[] } | null {
  // A chat may have put quotes or a sentence around it.
  const found = /\{[^{}]*\}/.exec(text)?.[0];
  if (found === undefined) {
    return null;
  }
  let given: unknown;
  try {
    given = JSON.parse(found);
  } catch {
    return null;
  }
  if (typeof given !== "object" || given === null) {
    return null;
  }
  const { theme, ...rest } = given as Record<string, unknown>;
  let tuning = designed();
  const skipped: string[] = [];
  for (const [key, value] of Object.entries(rest)) {
    if (key === "tint" && isTint(value)) {
      tuning = { ...tuning, tint: value };
    } else if (key === "reduceMotion" && typeof value === "boolean") {
      tuning = { ...tuning, reduceMotion: value };
    } else if (isSlider(key) && typeof value === "number" && Number.isFinite(value)) {
      tuning = { ...tuning, [key]: inRange(key, value) };
    } else {
      skipped.push(key);
    }
  }
  return { theme, tuning, skipped };
}
