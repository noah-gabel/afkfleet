// How the running app moves and looks, as the tuning panel sets it: a few numbers that become CSS
// variables on the app window (tokens.css says what reads them). Nothing in the app knows a time or a
// curve of its own.
import type { CSSProperties } from "react";

export type Tint = "cool" | "neutral" | "warm";

/** Everything the panel sets but light and dark, which is the bar's and the app's own choice too. */
export interface Tuning {
  /** How long a motion takes, as a factor on its designed time. */
  speed: number;
  /** 0 is a plain ease; above it a spring swings past its end. */
  bounce: number;
  /** How hard the spring pulls: a factor, 1 as designed. */
  stiffness: number;
  /** The density: a factor on every distance and size. */
  spacing: number;
  /** The accent's hue in degrees (oklch). */
  hue: number;
  tint: Tint;
  /** The corners, in pixels. */
  radius: number;
  reduceMotion: boolean;
}

/** The app as it's designed. Whoever asks their PC for less motion starts without any. */
export const DESIGNED: Tuning = {
  speed: 1,
  bounce: 0,
  stiffness: 1,
  spacing: 1,
  hue: 249,
  tint: "cool",
  radius: 4,
  reduceMotion: window.matchMedia("(prefers-reduced-motion: reduce)").matches,
};

type Slider = "speed" | "bounce" | "stiffness" | "spacing" | "hue" | "radius";
export const RANGES: Record<Slider, { min: number; max: number; step: number }> = {
  speed: { min: 0.25, max: 3, step: 0.05 },
  bounce: { min: 0, max: 0.6, step: 0.05 },
  stiffness: { min: 0.5, max: 2, step: 0.05 },
  spacing: { min: 0.75, max: 1.35, step: 0.05 },
  hue: { min: 0, max: 359, step: 1 },
  radius: { min: 0, max: 16, step: 1 },
};
export const TINTS: readonly { value: Tint; label: string }[] = [
  { value: "cool", label: "Cool" },
  { value: "neutral", label: "Neutral" },
  { value: "warm", label: "Warm" },
];

const isSlider = (key: string): key is Slider => Object.hasOwn(RANGES, key);

/** What `text` from the hash sets (`speed:1.5,tint:warm`), over the designed values. */
export function parseTuning(text: string | null): Tuning {
  let tuning = DESIGNED;
  for (const part of (text ?? "").split(",")) {
    const [key = "", raw = ""] = part.split(":");
    const tint = TINTS.find((one) => one.value === raw)?.value;
    if (key === "tint" && tint !== undefined) {
      tuning = { ...tuning, tint };
    } else if (key === "reduceMotion") {
      tuning = { ...tuning, reduceMotion: raw === "true" };
    } else if (isSlider(key) && raw !== "" && Number.isFinite(Number(raw))) {
      const { min, max } = RANGES[key];
      tuning = { ...tuning, [key]: Math.min(max, Math.max(min, Number(raw))) };
    }
  }
  return tuning;
}

/** The values that aren't the designed ones, for the hash. */
export function formatTuning(tuning: Tuning): string {
  return Object.entries(tuning)
    .filter(([key, value]) => value !== DESIGNED[key as keyof Tuning])
    .map(([key, value]) => `${key}:${value}`)
    .join(",");
}

/** A spring settles where it stays this close to its end. */
const SETTLED = 0.004;
/** How far a spring of stiffness 1 gets in a motion's designed time: its frequency times that time. */
const PULL = 6;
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

export interface Easing {
  /** A CSS easing function. */
  css: string;
  /** How much longer than designed it needs until it stands still. */
  stretch: number;
  /** The curve's points, for a drawing. */
  points: readonly number[];
}

/** The designed ease-out, `cubic-bezier(0, 0, 0.58, 1)`, close enough for a drawing. */
const PLAIN: Easing = {
  css: "ease-out",
  stretch: 1,
  points: Array.from({ length: SAMPLES + 1 }, (_, at) => 1 - (1 - at / SAMPLES) ** 1.75),
};

/** The curve every movement follows: the designed ease, or a damped spring as `linear()`. */
export function easingOf({ bounce, stiffness }: Pick<Tuning, "bounce" | "stiffness">): Easing {
  if (bounce === 0 && stiffness === 1) {
    return PLAIN;
  }
  const damping = 1 - bounce;
  let end = 30;
  while (end > 1 && Math.abs(1 - springAt(end - 0.1, damping)) < SETTLED) {
    end -= 0.1;
  }
  const points = Array.from({ length: SAMPLES + 1 }, (_, at) =>
    at === SAMPLES ? 1 : springAt((end * at) / SAMPLES, damping),
  );
  return {
    css: `linear(${points.map((point) => Number(point.toFixed(4))).join(", ")})`,
    stretch: end / (PULL * stiffness),
    points,
  };
}

/** The attributes that put `tuning` on the app window; what's as designed sets nothing. */
export function tuned(tuning: Tuning): {
  style: CSSProperties;
  "data-hue"?: "tuned";
  "data-tint"?: Tint;
  "data-motion"?: "reduce";
} {
  const { css, stretch } = easingOf(tuning);
  const variables: Record<string, string> = {
    "--motion-factor": String(tuning.speed),
    "--motion-stretch": stretch.toFixed(3),
    "--ease-move": css,
  };
  if (tuning.spacing !== DESIGNED.spacing) {
    variables["--spacing"] = `${0.25 * tuning.spacing}rem`;
  }
  if (tuning.radius !== DESIGNED.radius) {
    variables["--radius"] = `${tuning.radius}px`;
  }
  const hue = tuning.hue !== DESIGNED.hue;
  if (hue) {
    variables["--tune-hue"] = String(tuning.hue);
  }
  return {
    style: variables,
    ...(hue ? { "data-hue": "tuned" } : {}),
    ...(tuning.tint === DESIGNED.tint ? {} : { "data-tint": tuning.tint }),
    ...(tuning.reduceMotion ? { "data-motion": "reduce" } : {}),
  };
}
