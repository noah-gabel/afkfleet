// The app inside the window for D6: D9's, with the door before it, a person's own Minecraft in it, and the
// three options, which differ in when a person is asked what.
import { useEffect, useRef } from "react";
import { Dock } from "../d1/e/Dock";
import { PRESETS_ACTIVITY } from "../d9/D9App";
import type { SetupOption } from "../frame/choices";
import { usePc } from "../frame/pc";
import { type Activity, ActivityContext, type SetupParts } from "../shared/activity";
import { PicturesContext } from "../shared/pictures/Pixels";
import { useWorld } from "../shared/world/world";
import { AddBot } from "./AddBot";
import { Door } from "./Door";
import { areOn } from "./GamePictures";
import { GettingStarted } from "./GettingStarted";
import { BackIntoGuide, Guide } from "./Guide";
import { Invites } from "./Invites";
import { Next, NotYet } from "./NotYet";
import { Game, PlayAs } from "./PlayAs";
import { isBotDone } from "./progress";
import { PicturesOffer, ThisPc } from "./ThisPc";

const SHARED = { AddBot, NotYet, Next, PlayAs, Game, ThisPc, Invites } as const;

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
};

const ACTIVITIES: Readonly<Record<SetupOption, Activity>> = {
  a: { ...PRESETS_ACTIVITY, setup: PARTS.a },
  b: { ...PRESETS_ACTIVITY, setup: PARTS.b },
  c: { ...PRESETS_ACTIVITY, setup: PARTS.c },
};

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
        {!world.ready ? (
          <Door hasRail={option === "a"} />
        ) : option === "a" && setup?.guide.at === "on" ? (
          <Guide key={opened} />
        ) : (
          <Dock key={`app ${opened}`} />
        )}
      </PicturesContext>
    </ActivityContext>
  );
}
