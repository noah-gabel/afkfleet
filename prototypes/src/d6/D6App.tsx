// The app inside the window for D6: D9's, with the door and the guide before it and a person's own Minecraft in
// it.
import { useEffect, useMemo, useRef } from "react";
import { Dock } from "../d1/e/Dock";
import { PRESETS_ACTIVITY } from "../d9/D9App";
import { usePc } from "../frame/pc";
import { type Activity, ActivityContext } from "../shared/activity";
import { HeadsContext } from "../shared/icons";
import { PicturesContext } from "../shared/pictures/Pixels";
import { useWorld } from "../shared/world/world";
import { AddBot } from "./AddBot";
import { Door } from "./Door";
import { areOn } from "./GamePictures";
import { Invites } from "./Invites";
import { PersonLimit } from "./Limit";
import { HowHandled } from "./Linking";
import { NewCodes } from "./NewCodes";
import { Next, NotYet } from "./NotYet";
import { CardPlay, EndsGame, Game, PlayAs } from "./PlayAs";
import { nextThing } from "./progress";
import { type Passage, PassageContext } from "./Stages";
import { StartGuide } from "./StartGuide";
import { AtMicrosoft, RemoveAccount } from "./TakingAway";
import { ThisPc } from "./ThisPc";
import { StartHome, Welcome } from "./Welcome";

/** D6's own parts; another topic takes some of them in another way. */
export const SETUP: NonNullable<Activity["setup"]> = {
  AddBot,
  Home: StartHome,
  // The card is on the overview, so that's where the app opens while it has something to say, and where the
  // guide's passage into the app ends.
  opensHome: (world) => world.setup?.welcome === "plays" || nextThing(world) !== null,
  NotYet,
  Next,
  PlayAs,
  Game,
  CardPlay,
  RemoveAccount,
  AtMicrosoft,
  HowHandled,
  EndsGame,
  NewCodes,
  ThisPc,
  Invites,
  PersonLimit,
};

const ACTIVITY: Activity = { ...PRESETS_ACTIVITY, setup: SETUP };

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

/** `more`: what another topic built on this one has in its place. */
export function D6App({ more }: { more?: Partial<Activity> }) {
  const { world, act } = useWorld();
  const activity = useMemo(() => ({ ...ACTIVITY, ...more }), [more]);
  const { has } = usePc();
  const { setup } = world;
  // Another PC in the bar: what was kept on the last one isn't on this one.
  const was = useRef(has);
  useEffect(() => {
    if (was.current !== has) {
      was.current = has;
      act({ type: "setup", step: { do: "other-pc" } });
    }
  }, [has, act]);
  return (
    <ActivityContext value={activity}>
      <PicturesContext value={areOn(setup?.pictures)}>
        <GuideThenApp key={setup?.opened ?? 0} />
      </PicturesContext>
    </ActivityContext>
  );
}
