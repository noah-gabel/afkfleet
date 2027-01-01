// The app inside the window for D7: D4's decided page of a bot, with the open option's live view in its room, and
// the person's own play as a bot in one of two ways. What an option doesn't differ in is in this folder's own
// files: the stream and its states, the stage around a picture, and all that's said about a game.
import { TriangleAlertIcon, XIcon } from "lucide-react";
import { type ComponentType, useLayoutEffect, useMemo, useState } from "react";
import { JOBS_ACTIVITY } from "../d3/a/JobCards";
import { CardValues } from "../d4/CardValues";
import { PAGES } from "../d4/D4App";
import { D6App, SETUP } from "../d6/D6App";
import { PRESETS_ACTIVITY } from "../d9/D9App";
import type { ViewOption } from "../frame/choices";
import { useManages } from "../frame/rights";
import { useViewSwitches } from "../frame/view";
import type { Activity } from "../shared/activity";
import { Locked } from "../shared/locked";
import { Button } from "../shared/ui";
import { withoutPlayed } from "../shared/world/played";
import type { Bot } from "../shared/world/types";
import { PLAYED, type ViewRules } from "../shared/world/viewing";
import { useWorld } from "../shared/world/world";
import { ThroughItsEyes } from "./a/ThroughItsEyes";
import { FromOutside } from "./b/FromOutside";
import { MapAndWindow } from "./c/MapAndWindow";
import { Closing, EndsGame } from "./EndsGame";
import { type Large, LargeContext } from "./large";
import {
  AskContext,
  type Asking,
  CardPlay,
  Game,
  HeadPlay,
  OnPictureContext,
  useIsScreen,
} from "./Playing";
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
  const { view } = useWorld().world;
  const { chat } = useViewSwitches();
  const manages = useManages()(bot);
  const isScreen = useIsScreen(bot);
  const [asked, ask] = useState<string | null>(null);
  const [java, askJava] = useState<Asking["java"]>(null);
  const value = useMemo(() => ({ asked, ask, java, askJava }), [asked, java]);
  const played = view?.played ?? null;
  // What somebody typed and was told while they played as it isn't for everybody the bot is shared with.
  const isLess = !manages && chat === "played" && played !== null && bot.name === PLAYED;
  const shown = useMemo(
    () => (isLess ? { ...bot, chat: withoutPlayed(bot.chat, played) } : bot),
    [isLess, bot, played],
  );
  return isScreen ? (
    <PlayScreen bot={bot} />
  ) : (
    <AskContext value={value}>
      <Rooms bot={shown} />
    </AskContext>
  );
}

/** The overview, where somebody lands whose bot isn't shared with them any more: that's said first there. */
function Home() {
  const { world, act } = useWorld();
  const { view } = world;
  const bot = view?.unshared ?? null;
  const over = view?.over ?? null;
  const isTold = over?.readBy.includes(world.me) === true;
  const played = over?.how === "right" && over.whose === world.me;
  return (
    <>
      {bot === null || isTold ? null : (
        <section
          data-name="not-shared"
          role="status"
          aria-label={`${bot.name} isn't shared with you any more`}
          className="flex items-start gap-2 surface-card pad-card"
        >
          <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            {played ? (
              <p className="font-semibold">Your right to play as {bot.name} was taken away.</p>
            ) : null}
            <p>
              {bot.sharedBy ?? "Its owner"} stopped sharing {bot.name} with you.
            </p>
          </div>
          {over === null ? null : (
            <Button
              data-name="read-it"
              variant="ghost"
              size="icon-sm"
              aria-label="Close"
              onClick={() => act({ type: "view", step: { do: "read" } })}
            >
              <XIcon aria-hidden />
            </Button>
          )}
        </section>
      )}
      {SETUP.Home === undefined ? null : <SETUP.Home />}
    </>
  );
}

const { presets } = PRESETS_ACTIVITY;
const SHARED: Partial<Activity> = {
  BotPage,
  CardValues,
  Cards: whileFree(JOBS_ACTIVITY.Cards, "contents"),
  CardActions: whileFree(JOBS_ACTIVITY.CardActions, "contents"),
  setup: { ...SETUP, Home, PlayAs: HeadPlay, Game, CardPlay, EndsGame },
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

/** What the tuning panel sets of the made-up world itself, and not only of what's shown of it. */
function useRules() {
  const { world, act } = useWorld();
  const { after, asks, spot, payout, reminder, changes, edition, offers } = useViewSwitches();
  const now = world.bots.find(({ name }) => name === PLAYED)?.edition;
  // The same bot as it would be on the other edition.
  useLayoutEffect(() => {
    if (now !== undefined && now !== edition) {
      act({ type: "view", step: { do: "edition", edition } });
    }
  }, [now, edition, act]);
  const is = world.view?.rules;
  const rules = useMemo<ViewRules>(
    () => ({
      walks: after === "walks",
      asksAfter: Number(asks),
      isSpotless: spot === "none",
      paysAnywhere: payout === "at-once",
      remindsAfterAnHour: reminder === "hour",
      tellsChanges: changes === "told",
      isBedrockOut: offers === "not",
    }),
    [after, asks, spot, payout, reminder, changes, offers],
  );
  const isSet = is === undefined || JSON.stringify(is) === JSON.stringify(rules);
  useLayoutEffect(() => {
    if (!isSet) {
      act({ type: "view", step: { do: "rules", rules } });
    }
  }, [isSet, rules, act]);
}

/** What D7 gives the shared screens, for a topic that's built on it. */
export const VIEW_ACTIVITY = SHARED;

export function D7App({
  option,
  over,
}: {
  option: ViewOption;
  /** D8: what that topic has in its place. */
  over?: Partial<Activity>;
}) {
  useRules();
  const [isFilled, onFilled] = useState(false);
  const onPicture = useMemo(
    () => ({ has: option === "a", isFilled, onFilled }),
    [option, isFilled],
  );
  const more = useMemo<Partial<Activity>>(
    () => ({ ...SHARED, View: VIEWS[option], ...over }),
    [option, over],
  );
  // The bot's eyes are the large picture until the person says otherwise.
  const [large, setLarge] = useState<Large>("eyes");
  const kept = useMemo(() => ({ large, setLarge }), [large]);
  return (
    <LargeContext value={kept}>
      <OnPictureContext value={onPicture}>
        <D6App more={more} />
        <Closing />
      </OnPictureContext>
    </LargeContext>
  );
}
