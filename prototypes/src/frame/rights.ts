// Which right the signed-in person has on the bots others shared with them. It comes from the prototype's
// bar; on a bot of their own a person may do everything, and so may an Admin on a Member's (D9-8).
import { createContext, useContext } from "react";
import type { Bot } from "../shared/world/types";
import type { Right } from "./choices";

export const RightContext = createContext<Right>("control");

/**
 * Whether the person may change who gets something, a price, an amount or a schedule of `bot`, and pay
 * out by hand (D3-8, D3-11). It's also who's shown them, and the coordinates of its spot.
 */
export function useManages(): (bot: Pick<Bot, "sharedBy" | "byRole">) => boolean {
  const right = useContext(RightContext);
  return (bot) => bot.sharedBy === null || bot.byRole === true || right === "manage";
}

/** Whether the person may do more with `bot` than look at it: with View alone, nothing acts on it. */
export function useControls(): (bot: Pick<Bot, "sharedBy" | "byRole">) => boolean {
  const right = useContext(RightContext);
  return (bot) => bot.sharedBy === null || bot.byRole === true || right !== "view";
}
