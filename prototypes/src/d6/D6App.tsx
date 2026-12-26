// The app inside the window for D6: D9's, with the door before it, a person's own Minecraft in it, and the
// five options, which differ in when a person is asked what.
import { useEffect, useMemo, useRef } from "react";
import { Dock } from "../d1/e/Dock";
import { PRESETS_ACTIVITY } from "../d9/D9App";
import type { SetupOption } from "../frame/choices";
import { usePc } from "../frame/pc";
import { type Activity, ActivityContext, type SetupParts } from "../shared/activity";
import { HeadsContext } from "../shared/icons";
import { PicturesContext } from "../shared/pictures/Pixels";
import { useWorld } from "../shared/world/world";
import { AddBot } from "./AddBot";
import { Door } from "./Door";
import { areOn } from "./GamePictures";
import { GettingStarted } from "./GettingStarted";
import { BackIntoGuide, Guide } from "./Guide";
import { Invites } from "./Invites";
import { PersonLimit } from "./Limit";
import { HowHandled } from "./Linking";
import { NextCard } from "./NextCard";
import { Next, NotYet } from "./NotYet";
import { CardPlay, Game, PlayAs } from "./PlayAs";
import { isBotDone, nextThing } from "./progress";
import { type Passage, PassageContext } from "./Stages";
import { StartGuide } from "./StartGuide";
import { AtMicrosoft, RemoveAccount } from "./TakingAway";
import { PicturesOffer, ThisPc } from "./ThisPc";
import { StartHome, Welcome } from "./Welcome";

const SHARED = {
  AddBot,
  NotYet,
  Next,
  PlayAs,
  Game,
  CardPlay,
  RemoveAccount,
  AtMicrosoft,
  HowHandled,
  ThisPc,
  Invites,
  PersonLimit,
} as const;

const PARTS: Readonly<Record<SetupOption, SetupParts>> = {
  a: {
    ...SHARED,
    Home: BackIntoGuide,
    addFirst: "Add a bot",
    opensHome: ({ setup }) => setup?.guide.at === "left",
    staysHome: () => false,
  },
  b: {
    ...SHARED,
    Home: GettingStarted,
    addFirst: "Add a bot",
    opensHome: (world) =>
      world.setup?.list === "asked" || (world.setup?.list === "itself" && !isBotDone(world)),
    // The list is on the screen: its last lines are what comes next.
    staysHome: ({ setup }) => setup?.list !== "away",
  },
  c: {
    ...SHARED,
    addFirst: "Add your first bot",
    UnderInventory: PicturesOffer,
    opensHome: () => false,
    staysHome: () => false,
  },
  d: {
    ...SHARED,
    Home: NextCard,
    addFirst: "Add your first bot",
    // The card is on the overview, so that's where the app opens while it has something to say.
    opensHome: (world) => nextThing(world) !== null,
    staysHome: () => true,
  },
  e: {
    ...SHARED,
    Home: StartHome,
    addFirst: "Add your first bot",
    // And where the guide's passage into the app ends, whether the card has something to say or not.
    opensHome: (world) => world.setup?.welcome === "plays" || nextThing(world) !== null,
    staysHome: () => true,
  },
};

const ACTIVITIES: Readonly<Record<SetupOption, Activity>> = {
  a: { ...PRESETS_ACTIVITY, setup: PARTS.a },
  b: { ...PRESETS_ACTIVITY, setup: PARTS.b },
  c: { ...PRESETS_ACTIVITY, setup: PARTS.c },
  d: { ...PRESETS_ACTIVITY, setup: PARTS.d },
  e: { ...PRESETS_ACTIVITY, setup: PARTS.e },
};

/** Option E: the door and the guide after it, or the app, and the passage from the one into the other. */
function GuideThenApp() {
  const { world } = useWorld();
  const passage = useMemo<Passage>(() => ({ fills: {}, card: null }), []);
  return (
    <PassageContext value={passage}>
      {!world.ready ? (
        <Door rail="stages" />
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

export function D6App() {
  const { world, act } = useWorld();
  const { has, option } = usePc();
  const { setup } = world;
  // Another PC in the bar: what was kept on the last one isn't on this one.
  const was = useRef(has);
  useEffect(() => {
    if (was.current !== has) {
      was.current = has;
      act({ type: "setup", step: { do: "other-pc" } });
    }
  }, [has, act]);
  const opened = setup?.opened ?? 0;
  return (
    <ActivityContext value={ACTIVITIES[option]}>
      <PicturesContext value={areOn(setup?.pictures)}>
        {option === "e" ? (
          <GuideThenApp key={`app ${opened}`} />
        ) : !world.ready ? (
          <Door rail={option === "a" ? "steps" : "bars"} />
        ) : option === "a" && setup?.guide.at === "on" ? (
          // The guide shows a bot as the app does.
          <HeadsContext value={true}>
            <Guide key={opened} />
          </HeadsContext>
        ) : (
          <Dock key={`app ${opened}`} />
        )}
      </PicturesContext>
    </ActivityContext>
  );
}
