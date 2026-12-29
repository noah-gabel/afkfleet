// What goes wrong with the user's own values (D2-6), each with one way to do it otherwise. The tuning
// panel lists them, and the user switches an alternative on to see it in the running app: it changes only
// what its entry is about. An entry stands here only if it was seen or measured on a screen.
// The user has seen these four and keeps their own values (D2-9); the fifth, a result that was gone in
// 4 seconds, became the app's own behaviour: 8 seconds.
import { createContext, useContext } from "react";
import type { Persona } from "../shared/world/types";
import type { WindowSize } from "./choices";

export type AlternativeId = "tight" | "inventory" | "fix" | "labels";

/** The screen an entry shows on. */
export interface Visit {
  who: Persona;
  size: Exclude<WindowSize, "fill">;
  /** The bot whose page it is, or null for the overview. */
  bot: string | null;
}

export interface Alternative {
  id: AlternativeId;
  title: string;
  /** What goes wrong, and where. */
  problem: string;
  /** What's different with the alternative on. */
  instead: string;
  visit: Visit;
}

export const ALTERNATIVES: readonly Alternative[] = [
  {
    id: "tight",
    title: "Two whole bots at 800×600",
    problem:
      "In the smallest window the overview shows two bots whole. The third one's card is cut off, and an admin has five.",
    instead:
      "Less room in and around the cards: three or four are whole. The type stays as large as it is.",
    visit: { who: "admin", size: "800", bot: null },
  },
  {
    id: "inventory",
    title: "No inventory at 800×600",
    problem:
      "A bot's page in the smallest window shows nothing of the inventory: it's the last card of its column, below the window's end.",
    instead: "In a small window it's the first card at the right, over the live view.",
    visit: { who: "user", size: "800", bot: "BerryBot" },
  },
  {
    id: "fix",
    title: "“Start” is the loudest",
    problem:
      "The only button in the accent on the overview is “Start” on a bot that was stopped on purpose. The bot that needs you has a grey one.",
    instead: "The accent is on what helps a bot that needs you. “Start” is quiet on the overview.",
    visit: { who: "admin", size: "1100", bot: null },
  },
  {
    id: "labels",
    title: "Labels look like buttons",
    problem:
      "“Java”, “Stopped” and “HugoSMP preset” have the same grey ground as the buttons beside them, and nothing happens when they're pressed.",
    instead:
      "What can't be pressed has no ground: a label is small grey text, a state is its mark and its word.",
    visit: { who: "user", size: "1100", bot: "SpareAlt" },
  },
];

/** In D4 the board itself is the answer to where the inventory stands, so that entry is gone there. */
export const alternativesIn = (topic: string): readonly Alternative[] =>
  ALTERNATIVES.filter(({ id }) => !["d4", "d5", "d7"].includes(topic) || id !== "inventory");

export const isAlternative = (value: unknown): value is AlternativeId =>
  ALTERNATIVES.some(({ id }) => id === value);

/** `ids` without doubles, in the panel's order. */
export function inOrder(ids: readonly AlternativeId[]): readonly AlternativeId[] {
  return ALTERNATIVES.map(({ id }) => id).filter((id) => ids.includes(id));
}

/** The alternatives that are on, inside the app window. */
export const AlternativesContext = createContext<readonly AlternativeId[]>([]);

/** Whether the alternative `id` is on. */
export function useAlternative(id: AlternativeId): boolean {
  return useContext(AlternativesContext).includes(id);
}

/** Where the app opens because an entry's button led there; null where it opens by itself. */
export const VisitContext = createContext<Pick<Visit, "bot"> | null>(null);
