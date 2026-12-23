// How the running app moves and looks, as the tuning panel sets it: a few numbers that become CSS
// variables on the app window (tokens.css says what reads them). Nothing in the app knows a time or a
// curve of its own. What each look starts from is in looks.ts.
import type { CSSProperties } from "react";
import { DESIGNED, type LookId } from "./looks";

export type Tint = "cool" | "neutral" | "warm";

/** Everything the panel sets but the look, light and dark, and the density, which are the bar's too. */
export interface Tuning {
  /** How long a motion takes, as a factor on its designed time. */
  speed: number;
  /** 0 doesn't swing; above it a spring swings past its end. */
  bounce: number;
  /** How hard the spring pulls: a factor, 1 as designed. */
  stiffness: number;
  /** The room around things: a factor on today's app. */
  spacing: number;
  /** The type's size: a factor on today's app, whose text is 14 px. */
  type: number;
  /** The corners of controls, cards and sheets: one factor on the look's three sizes. */
  round: number;
  /** The shadows: 0 is none, 1 as the look that has them designs them. */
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
  spacing: { min: 0.75, max: 1.5, step: 0.05 },
  type: { min: 0.85, max: 1.3, step: 0.01 },
  round: { min: 0, max: 2, step: 0.05 },
  shadow: { min: 0, max: 2, step: 0.1 },
  blur: { min: 0, max: 20, step: 1 },
  // Above 1.75 look 2's words fall below AA on their own tinted ground.
  state: { min: 0, max: 1.75, step: 0.05 },
  hue: { min: 0, max: 359, step: 1 },
};
export const TINTS: readonly { value: Tint; label: string }[] = [
  { value: "cool", label: "Cool" },
  { value: "neutral", label: "Neutral" },
  { value: "warm", label: "Warm" },
];

export const isSlider = (key: string): key is Slider => Object.hasOwn(RANGES, key);
export const isTint = (value: unknown): value is Tint => TINTS.some((one) => one.value === value);

/** `value` inside its slider's range. */
export function inRange(of: Slider, value: number): number {
  const { min, max } = RANGES[of];
  return Math.min(max, Math.max(min, value));
}

/** What `text` from the hash sets (`speed:1.5,tint:warm`), over the values of `look`. */
export function parseTuning(text: string | null, look: LookId): Tuning {
  let tuning = DESIGNED[look];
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

/** What the person changed: the values that aren't those of `look`. */
export function changedFrom(look: LookId, tuning: Tuning): Partial<Tuning> {
  const designed = DESIGNED[look];
  return Object.fromEntries(
    Object.entries(tuning).filter(([key, value]) => value !== designed[key as keyof Tuning]),
  );
}

/** The same, for the hash. */
export function formatTuning(look: LookId, tuning: Tuning): string {
  return Object.entries(changedFrom(look, tuning))
    .map(([key, value]) => `${key}:${value}`)
    .join(",");
}

/** A spring settles where it stays this close to its end. */
const SETTLED = 0.004;
const SAMPLES = 40;

/** Where a spring let go at 0 stands on its way to 1, `at` its frequency times the time. */
function springAt(at: number, damping: number): number {
  if (damping >= 1) {
    return 1 - Math.exp(-at) * (1 + at);
  }
  const swing = Math.sqrt(1 - damping * damping);
  return (
    1 - Math.exp(-damping * at) * (Math.cos(swing * at) + (damping / swing) * Math.sin(swing * at))
  );
}

/** When a spring stands still, in its frequency times the time. */
function settlesAt(damping: number): number {
  let end = 30;
  while (end > 1 && Math.abs(1 - springAt(end - 0.1, damping)) < SETTLED) {
    end -= 0.1;
  }
  return end;
}

export interface Easing {
  /** A CSS easing function. */
  css: string;
  /** How much longer than designed it needs until it stands still: 1 with the look's own spring. */
  stretch: number;
  /** The curve's points, for a drawing. */
  points: readonly number[];
}

/** Look 1's ease-out, `cubic-bezier(0, 0, 0.58, 1)`, close enough for a drawing. */
const PLAIN: Easing = {
  css: "ease-out",
  stretch: 1,
  points: Array.from({ length: SAMPLES + 1 }, (_, at) => 1 - (1 - at / SAMPLES) ** 1.75),
};

/**
 * The curve every movement follows: a damped spring as `linear()`, or look 1's plain ease until its
 * spring is touched. A look's designed time is the time until its own spring stands still; a looser or a
 * bouncier one takes longer by as much as it needs to.
 */
export function easingOf(
  { bounce, stiffness }: Pick<Tuning, "bounce" | "stiffness">,
  look: LookId,
): Easing {
  if (look === "1" && bounce === 0 && stiffness === 1) {
    return PLAIN;
  }
  const damping = 1 - bounce;
  const end = settlesAt(damping);
  const designed = DESIGNED[look];
  const points = Array.from({ length: SAMPLES + 1 }, (_, at) =>
    at === SAMPLES ? 1 : springAt((end * at) / SAMPLES, damping),
  );
  return {
    css: `linear(${points.map((point) => Number(point.toFixed(4))).join(", ")})`,
    stretch: (end * designed.stiffness) / (settlesAt(1 - designed.bounce) * stiffness),
    points,
  };
}

/** The attributes that put `tuning` over `look` on the app window. `slow`: how many times slower. */
export function tuned(
  look: LookId,
  tuning: Tuning,
  slow: number,
): {
  style: CSSProperties;
  "data-look": LookId;
  "data-hue"?: "tuned";
  "data-tint"?: Tint;
  "data-states"?: "quieter";
  "data-motion"?: "reduce";
} {
  const { css, stretch } = easingOf(tuning, look);
  const designed = DESIGNED[look];
  const variables: Record<string, string> = {
    "--motion-factor": String(tuning.speed),
    "--motion-stretch": stretch.toFixed(3),
    "--motion-slow": String(slow),
    "--ease-move": css,
    "--room": String(tuning.spacing),
    "--type": String(tuning.type),
    "--round": String(tuning.round),
    "--shadow": String(tuning.shadow),
    "--state": String(tuning.state),
    "--behind": tuning.blur === 0 ? "none" : `blur(${tuning.blur}px)`,
    "--tune-hue": String(tuning.hue),
  };
  return {
    style: variables,
    "data-look": look,
    ...(tuning.hue === designed.hue ? {} : { "data-hue": "tuned" }),
    ...(tuning.tint === designed.tint ? {} : { "data-tint": tuning.tint }),
    ...(tuning.state < 1 ? { "data-states": "quieter" } : {}),
    ...(tuning.reduceMotion ? { "data-motion": "reduce" } : {}),
  };
}

/** The settings as one text to hand on, and everything it can hold. */
export interface Handed {
  look: LookId;
  density: string;
  theme: string;
  tuning: Tuning;
}

/** `handed` as one line of JSON, every value in it. */
export function writeSettings({ look, density, theme, tuning }: Handed): string {
  return JSON.stringify({ look: Number(look), density, theme, ...tuning });
}

/**
 * What a settings text says, or null if it's none. A value it leaves out or that makes no sense is the
 * look's; `skipped` names the ones that weren't understood.
 */
export function readSettings(
  text: string,
): { look: LookId; density: unknown; theme: unknown; tuning: Tuning; skipped: string[] } | null {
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
  const { look: number, density, theme, ...rest } = given as Record<string, unknown>;
  const look = String(number);
  if (look !== "1" && look !== "2" && look !== "3") {
    return null;
  }
  let tuning = DESIGNED[look];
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
  return { look, density, theme, tuning, skipped };
}
