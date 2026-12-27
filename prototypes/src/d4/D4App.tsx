// The app inside the window for D4: D6's, with the open option's page of a bot in the place of the board.
import { type ComponentType, useMemo } from "react";
import { D6App } from "../d6/D6App";
import type { PageOption } from "../frame/choices";
import type { Activity } from "../shared/activity";
import type { Bot } from "../shared/world/types";
import { Board } from "./Board";
import { CardValues } from "./CardValues";
import { Rooms } from "./Rooms";
import { Stage } from "./Stage";

const PAGES: Readonly<Record<PageOption, ComponentType<{ bot: Bot }>>> = {
  a: Board,
  b: Stage,
  c: Rooms,
};

export function D4App({ option }: { option: PageOption }) {
  const more = useMemo<Partial<Activity>>(() => ({ BotPage: PAGES[option], CardValues }), [option]);
  return <D6App more={more} />;
}
