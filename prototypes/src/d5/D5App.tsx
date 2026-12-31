// The app inside the window for D5: D4's with its decided page of a bot, and the decided chat (option B, the
// channels, mended once: D5-1 to D5-17) in the chat's room. The three options that weren't chosen are gone.
import { useLayoutEffect, useMemo } from "react";
import { CardValues } from "../d4/CardValues";
import { PAGES } from "../d4/D4App";
import { D6App } from "../d6/D6App";
import { PRESETS_ACTIVITY } from "../d9/D9App";
import { useChatSwitches } from "../frame/chat";
import type { ChatOption } from "../frame/choices";
import type { Activity } from "../shared/activity";
import { HEARD_BY } from "../shared/world/hugoChat";
import { useWorld } from "../shared/world/world";
import { KindChat } from "./kinds/KindChat";
import { RoomNews } from "./RoomNews";

export function D5App(_: { option: ChatOption }) {
  const { world, act } = useWorld();
  const { edition } = useChatSwitches();
  const now = world.bots.find(({ name }) => name === HEARD_BY)?.edition;
  // The bar's: the same bot, as it would be on the other edition.
  useLayoutEffect(() => {
    if (now !== undefined && now !== edition) {
      act({ type: "chat", step: { do: "edition", bot: HEARD_BY, edition } });
    }
  }, [now, edition, act]);
  const more = useMemo<Partial<Activity>>(
    () => ({
      BotPage: PAGES.c,
      CardValues,
      Chat: KindChat,
      ChatNews: RoomNews,
      isBandSmallInChat: true,
      ...(PRESETS_ACTIVITY.presets === undefined ? {} : { presets: PRESETS_ACTIVITY.presets }),
    }),
    [],
  );
  return <D6App more={more} />;
}
