// The app inside the window for D4: D6's, with the open option's page of a bot in the place of the board.
import { type ComponentType, useMemo, useState } from "react";
import { D6App } from "../d6/D6App";
import type { PageOption } from "../frame/choices";
import { PlaceContext } from "../frame/page";
import type { Activity } from "../shared/activity";
import type { Bot } from "../shared/world/types";
import { Board } from "./Board";
import { CardValues } from "./CardValues";
import { Rooms } from "./Rooms";
import { Stage } from "./Stage";
import { useSwitches } from "./told";

/** The page of an option, with the one press for all of it that says where the bot stands. */
function withPlace(Page: ComponentType<{ bot: Bot }>) {
  return function WithPlace({ bot }: { bot: Bot }) {
    const { place } = useSwitches();
    // For this bot, and until its page is left.
    const [shownOf, setShownOf] = useState<string | null>(null);
    const isShown = place === "sight" || shownOf === bot.name;
    const value = useMemo(
      () => ({ isShown, setShown: (shown: boolean) => setShownOf(shown ? bot.name : null) }),
      [isShown, bot.name],
    );
    return (
      <PlaceContext value={value}>
        <Page bot={bot} />
      </PlaceContext>
    );
  };
}

export const PAGES: Readonly<Record<PageOption, ComponentType<{ bot: Bot }>>> = {
  a: withPlace(Board),
  b: withPlace(Stage),
  c: withPlace(Rooms),
};

export function D4App({ option }: { option: PageOption }) {
  const more = useMemo<Partial<Activity>>(() => ({ BotPage: PAGES[option], CardValues }), [option]);
  return <D6App more={more} />;
}
