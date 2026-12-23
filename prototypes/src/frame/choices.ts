// The prototype bar's choices, kept in the URL's hash (`#o=b&who=user&w=800&t=dark`), so a link or
// a reload keeps them, also from `file://`. A value the hash doesn't know falls back to the default.
import { useCallback, useEffect, useState } from "react";
import type { Persona } from "../shared/world/types";

/** The structures of D1: the first three, D, the mix their reviews pointed to, and E, the user's. */
export type OptionId = "a" | "b" | "c" | "d" | "e";
/** The app window's size. */
export type WindowSize = "800" | "1100" | "fill";
/** The app's theme. */
export type Theme = "light" | "dark";

/** What the bar holds. */
export interface Choices {
  option: OptionId;
  who: Persona;
  size: WindowSize;
  theme: Theme;
  /** With `only=a` the bar hides the option switch: a friend tests one option and sees no other. */
  only: OptionId | null;
}

/** One choice's values with their names, in the bar's order. */
export type Values<T extends string> = readonly { value: T; label: string }[];

export const OPTIONS: Values<OptionId> = [
  { value: "a", label: "A · Bots home" },
  { value: "b", label: "B · Bot rail" },
  { value: "c", label: "C · Server board" },
  { value: "d", label: "D · Bots list" },
  { value: "e", label: "E · Rail and list" },
];
export const PEOPLE: Values<Persona> = [
  { value: "new", label: "New friend" },
  { value: "user", label: "Normal user" },
  { value: "admin", label: "Admin and script author" },
];
export const SIZES: Values<WindowSize> = [
  { value: "800", label: "800×600" },
  { value: "1100", label: "1100×720" },
  { value: "fill", label: "Fill" },
];
export const THEMES: Values<Theme> = [
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

function known<T extends string>(values: Values<T>, raw: string | null): T | null {
  return values.find((one) => one.value === raw)?.value ?? null;
}

/** The choices `hash` names. */
export function parseChoices(hash: string): Choices {
  const given = new URLSearchParams(hash.replace(/^#/, ""));
  const only = known(OPTIONS, given.get("only"));
  return {
    option: only ?? known(OPTIONS, given.get("o")) ?? "a",
    who: known(PEOPLE, given.get("who")) ?? "user",
    size: known(SIZES, given.get("w")) ?? "1100",
    theme: known(THEMES, given.get("t")) ?? "light",
    only,
  };
}

/** `choices` as the URL's hash. */
export function formatChoices(choices: Choices): string {
  const first = choices.only === null ? `o=${choices.option}` : `only=${choices.only}`;
  return `#${first}&who=${choices.who}&w=${choices.size}&t=${choices.theme}`;
}

/** The URL's choices, and how to change some of them. */
export function useChoices(): [Choices, (change: Partial<Choices>) => void] {
  const [choices, setChoices] = useState(() => parseChoices(window.location.hash));
  useEffect(() => {
    const read = () => setChoices(parseChoices(window.location.hash));
    window.addEventListener("hashchange", read);
    return () => window.removeEventListener("hashchange", read);
  }, []);
  // Replaced, not pushed: the browser's Back leaves the prototype instead of undoing the bar.
  useEffect(() => {
    window.history.replaceState(null, "", formatChoices(choices));
  }, [choices]);
  const change = useCallback((some: Partial<Choices>) => {
    setChoices((now) => ({ ...now, ...some }));
  }, []);
  return [choices, change];
}
