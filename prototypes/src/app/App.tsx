// The app inside the window: every topic's decided design as one. The door and the guide come first, then the
// bots' column with the overview and the screens (D1), a bot's page with its rooms (D4), its jobs (D3), the chat
// (D5), the server presets (D9), the live view and playing as a bot (D7), and what a Bedrock account adds (D8).
// A screen asks for its parts through `Activity`, so each topic's are in its own folder.
import { type ComponentType, useEffect, useMemo, useRef, useState } from "react";
import { JOBS_ACTIVITY } from "../d3/a/JobCards";
import { CardValues } from "../d4/CardValues";
import { BotPage as Rooms } from "../d4/Rooms";
import { KindChat } from "../d5/kinds/KindChat";
import { RoomNews } from "../d5/RoomNews";
import { Door } from "../d6/Door";
import { areOn } from "../d6/GamePictures";
import { SETUP } from "../d6/parts";
import { type Passage, PassageContext } from "../d6/Stages";
import { StartGuide } from "../d6/StartGuide";
import { Welcome } from "../d6/Welcome";
import { MapAndWindow } from "../d7/c/MapAndWindow";
import { Closing, EndsGame } from "../d7/EndsGame";
import { type Large, LargeContext } from "../d7/large";
import { AskContext, CardPlay, Game, HeadPlay } from "../d7/Playing";
import { AddBot, BEDROCK, Keeps, Notices } from "../d8/Parts";
import { PRESETS } from "../d9/parts";
import { isMade, ranOnBedrock } from "../d10/shelf";
import { usePc } from "../frame/pc";
import { type Activity, ActivityContext } from "../shared/activity";
import { HeadsContext } from "../shared/icons";
import { Locked } from "../shared/locked";
import { PicturesContext } from "../shared/pictures/Pixels";
import { jobOfBot } from "../shared/world/bedrock";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Broken, SilentStart } from "../today/Before";
import { useNow } from "../today/now";
import { Dock } from "./Dock";
import { Home } from "./Home";

/** What can change a bot stays where it is while somebody plays as it, and says why it's off. */
function whileFree(Part: ComponentType<{ bot: Bot }>) {
  return function WhileFree({ bot }: { bot: Bot }) {
    return (
      <Locked bot={bot} className="contents">
        <Part bot={bot} />
      </Locked>
    );
  };
}

/** The bot's page, with what's asked under its head about a game. */
function BotPage({ bot }: { bot: Bot }) {
  const [asked, ask] = useState<string | null>(null);
  const value = useMemo(() => ({ asked, ask }), [asked]);
  return (
    <AskContext value={value}>
      <Rooms bot={bot} />
    </AskContext>
  );
}

/** Under the page's head and on a card: what a Bedrock bot has to say comes with what's said about a game. */
function withNotices(Part: ComponentType<{ bot: Bot }>, isOnCard = false) {
  return function WithNotices({ bot }: { bot: Bot }) {
    return (
      <>
        <Part bot={bot} />
        {isOnCard ? (
          // Under the card's buttons, which stand in one row.
          <div className="basis-full empty:hidden">
            <Notices bot={bot} onCard />
          </div>
        ) : (
          <Notices bot={bot} />
        )}
      </>
    );
  };
}

/** On the job: that it waits, and whether a Bedrock bot's sell menu keeps its items. */
function Held({ bot }: { bot: Bot }) {
  return (
    <>
      <PRESETS.Held bot={bot} />
      <Keeps bot={bot} />
    </>
  );
}

const ACTIVITY: Activity = {
  ...JOBS_ACTIVITY,
  Cards: whileFree(JOBS_ACTIVITY.Cards),
  CardActions: whileFree(JOBS_ACTIVITY.CardActions),
  CardValues,
  BotPage,
  Chat: KindChat,
  ChatNews: RoomNews,
  View: MapAndWindow,
  presets: {
    ...PRESETS,
    Held,
    Line: whileFree(PRESETS.Line),
    News: whileFree(PRESETS.News),
  },
  setup: {
    ...SETUP,
    AddBot,
    Home,
    PlayAs: HeadPlay,
    Game: withNotices(Game),
    CardPlay: withNotices(CardPlay, true),
    EndsGame,
  },
  bedrock: BEDROCK,
};

/** The door and the guide after it, or the app, and the passage from the one into the other. */
function GuideThenApp() {
  const { world } = useWorld();
  const passage = useMemo<Passage>(() => ({ fills: {}, card: null }), []);
  return (
    <PassageContext value={passage}>
      {!world.ready ? (
        <Door />
      ) : world.setup?.guide.at === "on" ? (
        <HeadsContext value={true}>
          <StartGuide />
        </HeadsContext>
      ) : (
        <Welcome>
          <Dock />
        </Welcome>
      )}
    </PassageContext>
  );
}

export function App() {
  const { world, act } = useWorld();
  const { has } = usePc();
  const { setup } = world;
  const { isBroken, atDoor } = useNow();
  // Another PC in the bar: what was kept on the last one isn't on this one.
  const was = useRef(has);
  useEffect(() => {
    if (was.current !== has) {
      was.current = has;
      act({ type: "setup", step: { do: "other-pc" } });
    }
  }, [has, act]);
  // A job somebody made is known to work on Bedrock once a Bedrock bot of this fleet does it (D8-10).
  const onBedrock = world.bots
    .filter(({ edition, state }) => edition === "bedrock" && state === "online")
    .map(jobOfBot)
    .filter(isMade)
    .join(" ");
  useEffect(() => {
    for (const id of onBedrock.split(" ")) {
      ranOnBedrock(id);
    }
  }, [onBedrock]);
  // The bot's eyes are the large picture until the person says otherwise.
  const [large, setLarge] = useState<Large>("eyes");
  const kept = useMemo(() => ({ large, setLarge }), [large]);
  if (isBroken) {
    return <Broken />;
  }
  if (atDoor === "silent") {
    return <SilentStart />;
  }
  return (
    <ActivityContext value={ACTIVITY}>
      <PicturesContext value={areOn(setup?.pictures)}>
        <LargeContext value={kept}>
          <GuideThenApp key={setup?.opened ?? 0} />
          <Closing />
        </LargeContext>
      </PicturesContext>
    </ActivityContext>
  );
}
