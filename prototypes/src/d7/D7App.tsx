// The app inside the window for D7: D4's decided page of a bot, with the open option's live view in its room, and
// the person's own play as a bot in one of two ways. What an option doesn't differ in is in this folder's own
// files: the stream and its states, the stage around a picture, and all that's said about a game.
import { type ComponentType, useLayoutEffect, useMemo, useState } from "react";
import { JOBS_ACTIVITY } from "../d3/a/JobCards";
import { CardValues } from "../d4/CardValues";
import { PAGES } from "../d4/D4App";
import { D6App, SETUP } from "../d6/D6App";
import { PRESETS_ACTIVITY } from "../d9/D9App";
import type { ViewOption } from "../frame/choices";
import { useViewSwitches } from "../frame/view";
import type { Activity } from "../shared/activity";
import { Locked } from "../shared/locked";
import type { Bot } from "../shared/world/types";
import { PLAYED } from "../shared/world/viewing";
import { useWorld } from "../shared/world/world";
import { ThroughItsEyes } from "./a/ThroughItsEyes";
import { FromOutside } from "./b/FromOutside";
import { MapAndWindow } from "./c/MapAndWindow";
import { AskContext, CardPlay, Game, HeadPlay, OnPictureContext, useIsScreen } from "./Playing";
import { PlayScreen } from "./PlayScreen";

const VIEWS: Readonly<Record<ViewOption, ComponentType<{ bot: Bot }>>> = {
  a: ThroughItsEyes,
  b: FromOutside,
  c: MapAndWindow,
};

/** What can change a bot stays where it is while somebody plays as it, and says why it's off. */
function whileFree(Part: ComponentType<{ bot: Bot }>, className?: string) {
  return function WhileFree({ bot }: { bot: Bot }) {
    return (
      <Locked bot={bot} {...(className === undefined ? {} : { className })}>
        <Part bot={bot} />
      </Locked>
    );
  };
}

const Rooms = PAGES.c;

/** The bot's page, or in its place the screen of the person's own play. */
function BotPage({ bot }: { bot: Bot }) {
  const isScreen = useIsScreen(bot);
  const [asked, ask] = useState<string | null>(null);
  const value = useMemo(() => ({ asked, ask }), [asked]);
  return isScreen ? (
    <PlayScreen bot={bot} />
  ) : (
    <AskContext value={value}>
      <Rooms bot={bot} />
    </AskContext>
  );
}

const { presets } = PRESETS_ACTIVITY;
const SHARED: Partial<Activity> = {
  BotPage,
  CardValues,
  Cards: whileFree(JOBS_ACTIVITY.Cards, "contents"),
  CardActions: whileFree(JOBS_ACTIVITY.CardActions, "contents"),
  setup: { ...SETUP, PlayAs: HeadPlay, Game, CardPlay },
  ...(presets === undefined
    ? {}
    : {
        presets: {
          ...presets,
          Line: whileFree(presets.Line, "contents"),
          News: whileFree(presets.News, "contents"),
        },
      }),
};

export function D7App({ option }: { option: ViewOption }) {
  const { world, act } = useWorld();
  const { edition, after } = useViewSwitches();
  const now = world.bots.find(({ name }) => name === PLAYED)?.edition;
  // The tuning panel's: the same bot as it would be on the other edition, and whether it walks back.
  useLayoutEffect(() => {
    if (now !== undefined && now !== edition) {
      act({ type: "view", step: { do: "edition", edition } });
    }
  }, [now, edition, act]);
  const walks = after === "walks";
  const isSet = world.view === null || world.view.walks === walks;
  useLayoutEffect(() => {
    if (!isSet) {
      act({ type: "view", step: { do: "walks", on: walks } });
    }
  }, [isSet, walks, act]);
  const more = useMemo<Partial<Activity>>(() => ({ ...SHARED, View: VIEWS[option] }), [option]);
  return (
    <OnPictureContext value={option === "a"}>
      <D6App more={more} />
    </OnPictureContext>
  );
}
