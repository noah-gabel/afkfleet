// The app inside the window for D5: D4's with its decided page of a bot, and the open option's chat in the
// chat's room.
import { type ComponentType, useLayoutEffect, useMemo } from "react";
import { CardValues } from "../d4/CardValues";
import { PAGES } from "../d4/D4App";
import { D6App } from "../d6/D6App";
import { PRESETS_ACTIVITY } from "../d9/D9App";
import { useChatSwitches } from "../frame/chat";
import type { ChatOption } from "../frame/choices";
import type { Activity, PresetParts } from "../shared/activity";
import { HEARD_BY } from "../shared/world/hugoChat";
import { useWorld } from "../shared/world/world";
import { MarkedChat } from "./a/MarkedChat";
import { RulesLink } from "./a/RulesLink";
import { RulesScreen } from "./a/RulesScreen";
import { rulesOf } from "./a/screen";
import { ChannelChat } from "./b/ChannelChat";
import { FoldedChat } from "./c/FoldedChat";
import { PointedChat } from "./d/PointedChat";
import { RoomNews, SaidCount } from "./RoomNews";

const Servers = PRESETS_ACTIVITY.presets?.Screen;

/** Option A has one screen more under Servers: a server's chat rules. */
const WithRules: ComponentType<{ screen: string | null }> = ({ screen }) => {
  const server = rulesOf(screen);
  return server !== null ? (
    <RulesScreen key={server} server={server} />
  ) : Servers === undefined ? null : (
    <Servers screen={screen} />
  );
};

const PARTS: Readonly<
  Record<ChatOption, Pick<Activity, "Chat" | "ChatNews"> & { presets?: Partial<PresetParts> }>
> = {
  a: {
    Chat: MarkedChat,
    ChatNews: RoomNews,
    presets: { Screen: WithRules, ChatRules: RulesLink },
  },
  b: { Chat: ChannelChat, ChatNews: RoomNews },
  c: { Chat: FoldedChat, ChatNews: SaidCount },
  d: { Chat: PointedChat, ChatNews: SaidCount },
};

export function D5App({ option }: { option: ChatOption }) {
  const { world, act } = useWorld();
  const { edition } = useChatSwitches();
  const now = world.bots.find(({ name }) => name === HEARD_BY)?.edition;
  // The bar's: the same bot, as it would be on the other edition.
  useLayoutEffect(() => {
    if (now !== undefined && now !== edition) {
      act({ type: "chat", step: { do: "edition", bot: HEARD_BY, edition } });
    }
  }, [now, edition, act]);
  const more = useMemo<Partial<Activity>>(() => {
    const { presets, ...parts } = PARTS[option];
    return {
      BotPage: PAGES.c,
      CardValues,
      ...parts,
      ...(PRESETS_ACTIVITY.presets === undefined
        ? {}
        : { presets: { ...PRESETS_ACTIVITY.presets, ...presets } }),
    };
  }, [option]);
  return <D6App more={more} />;
}
