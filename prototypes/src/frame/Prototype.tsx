// The whole page: the prototype's bar, and under it the app window with the chosen option for the
// chosen person. D1's options share one fake world, so the same bots can be compared five times. D3's
// each start from the same state: switching the option there starts over, as another person or Start over
// does in every topic, and D4's, D5's and D7's do as well. D6 and D9 are one thing each, without options.
import { useCallback, useEffect, useState } from "react";
import { OptionApp } from "../d1/OptionApp";
import { D3App } from "../d3/D3App";
import { startActivity } from "../d3/start";
import { D4App } from "../d4/D4App";
import { OPENS, startPage } from "../d4/start";
import { D5App } from "../d5/D5App";
import { startChat } from "../d5/start";
import { D6App } from "../d6/D6App";
import { startSetup } from "../d6/start";
import { D7App } from "../d7/D7App";
import { startView } from "../d7/start";
import { D8App } from "../d8/D8App";
import { startBedrock } from "../d8/start";
import { D9App } from "../d9/D9App";
import { startPresets } from "../d9/start";
import { MotionLab } from "../lab/MotionLab";
import { OrderProvider } from "../shared/order";
import { usePixels } from "../shared/pictures/Pixels";
import { seed } from "../shared/world/seed";
import { WorldProvider } from "../shared/world/world";
import { AppWindow } from "./AppWindow";
import { type Visit, VisitContext } from "./alternatives";
import { Bar } from "./Bar";
import { Become, BecomeWith } from "./Become";
import { ChatSwitchesContext } from "./chat";
import {
  activityOption,
  chatOption,
  pageOption,
  SPEEDS,
  useChoices,
  viewerOf,
  viewOption,
} from "./choices";
import { GamePanel } from "./GamePanel";
import { LookQuestion } from "./LookQuestion";
import { BLUR, designedOf, type LookId } from "./looks";
import { NamePicker } from "./NamePicker";
import { BotPageContext, PAGE_DECIDED } from "./page";
import { PcContext } from "./pc";
import { PresetContext } from "./preset";
import { RightContext } from "./rights";
import { TaskStrip } from "./TaskStrip";
import { TuningPanel } from "./TuningPanel";
import { ThemeContext } from "./theme";
import { changedFrom } from "./tuning";
import { isBedrockOut, PlayingContext, ViewSwitchesContext } from "./view";

/** D4, D5 and D7 open on the page they're about. */
const AT_ITS_PAGE = { bot: OPENS, nth: 0 };

export function Prototype() {
  const [choices, change] = useChoices();
  const { topic, option, look, moves, who, size, theme, preset, time, tuning } = choices;
  usePixels();
  // A number for each start: the same person's data can be made again.
  const [run, setRun] = useState(0);
  // The app that's open: another one of these starts on its own first screen.
  const { role, pc } = choices;
  const opened = `${topic} ${option} ${who} ${topic === "d6" ? role : ""} ${run}`;
  // Where an entry of the panel led. It counts for the app it was opened in, and each visit is a new one.
  const [visit, setVisit] = useState<{ bot: string | null; app: string; nth: number } | null>(null);
  const goTo = (to: Visit) => {
    const there = { topic: "d3", option: "a", who: to.who, size: to.size, lab: false } as const;
    change(there);
    setVisit((now) => ({
      bot: to.bot,
      app: `${there.topic} ${there.option} ${there.who}  ${run}`,
      nth: (now?.nth ?? 0) + 1,
    }));
  };
  const visited =
    visit?.app === opened
      ? visit
      : (topic === "d4" && who !== "new") || topic === "d5" || topic === "d7"
        ? AT_ITS_PAGE
        : null;

  // How many times slower the motions go, to look at them; not a setting anybody hands on.
  const [slow, setSlow] = useState(1);
  // The look that was asked for while the person's own values are on.
  const [asked, setAsked] = useState<LookId | null>(null);
  const changed = changedFrom(look, tuning);
  const takeLook = (next: LookId, keep: boolean) => {
    change({ look: next, tuning: { ...designedOf(next), ...(keep ? changed : {}) } });
    setAsked(null);
  };

  // `.light` as well: without either class the stylesheet follows the system.
  useEffect(() => {
    const classes = document.documentElement.classList;
    classes.toggle("dark", theme === "dark");
    classes.toggle("light", theme === "light");
  }, [theme]);

  const inD1 = topic === "d1";
  const activity = activityOption(option);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another run is a reason for a new world
  const startD1 = useCallback(() => seed(who), [who, run]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: so is coming back from another topic
  const startD3 = useCallback(() => startActivity(who, activity), [who, run, activity, topic]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: as for D3
  const startD9 = useCallback(() => startPresets(who), [who, run, topic]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: as for D3
  const startD6 = useCallback(() => startSetup(who, role), [who, role, run, topic]);
  // D4's options start alike too, each time one is opened: the task begins again.
  // biome-ignore lint/correctness/useExhaustiveDependencies: so is another option
  const startD4 = useCallback(() => startPage(who, role), [who, role, run, topic, option]);
  // D5's as well. Another right isn't another start: the Owner has to see what the Member suggested.
  // biome-ignore lint/correctness/useExhaustiveDependencies: as for D4
  const startD5 = useCallback(() => startChat(chatOption(option)), [run, topic, option]);
  // D7's as well: each option starts with nobody but Fieldmouse near. So does BerryBot once it's a Bedrock bot
  // that can't be played as: no game it had until then can be left, nor what came of one.
  const isOut = isBedrockOut(choices.view);
  // biome-ignore lint/correctness/useExhaustiveDependencies: as for D4
  const startD7 = useCallback(
    () => startView(isOut ? "bedrock" : "java"),
    [run, topic, option, isOut],
  );
  // D8's is D7's with Bedrock accounts in it, for the fleet's Owner or a Member.
  // biome-ignore lint/correctness/useExhaustiveDependencies: as for D4
  const startD8 = useCallback(() => startBedrock(who), [who, run, topic]);
  return (
    <ThemeContext
      value={{
        theme,
        setTheme: (next) => change({ theme: next }),
        blur: tuning.blur > 0,
        setBlur: (on) => change({ tuning: { ...tuning, blur: on ? BLUR : 0 } }),
      }}
    >
      <PresetContext
        value={{
          on: topic !== "d3" || preset === "on",
          setOn: (on) => change({ preset: on ? "on" : "off" }),
        }}
      >
        <RightContext value={choices.right}>
          <WorldProvider
            starts={{
              d1: startD1,
              d3: startD3,
              d4: startD4,
              d5: startD5,
              d6: startD6,
              d7: startD7,
              d8: startD8,
              d9: startD9,
            }}
            at={topic}
            speed={inD1 ? SPEEDS.real : SPEEDS[time]}
          >
            {topic === "d5" ? <Become who={who} /> : null}
            {topic === "d7" ? <BecomeWith viewer={viewerOf(choices)} /> : null}
            <div className="flex h-dvh flex-col bg-desk">
              <Bar
                choices={choices}
                onChange={change}
                onLook={(next) => {
                  if (next === look || Object.keys(changed).length === 0) {
                    takeLook(next, true);
                  } else {
                    setAsked(next);
                  }
                }}
                onMoves={(next) => change({ moves: next })}
                onStartOver={() => {
                  setRun((now) => now + 1);
                  change({ room: null });
                }}
              />
              {topic === "d5" || topic === "d7" || topic === "d8" ? (
                <TaskStrip key={`${topic} ${option} ${run}`} topic={topic} />
              ) : null}
              {topic === "d7" ? <GamePanel /> : null}
              {asked === null ? null : (
                <LookQuestion
                  look={asked}
                  changed={Object.keys(changed).length}
                  onKeep={() => takeLook(asked, true)}
                  onTake={() => takeLook(asked, false)}
                  onCancel={() => setAsked(null)}
                />
              )}
              <div className="flex min-h-0 flex-1">
                {/* Apart, so nothing of the app lies over a menu of the bar. */}
                <div className="isolate flex min-w-0 flex-1 overflow-auto">
                  {choices.lab ? (
                    <MotionLab
                      look={look}
                      moves={moves}
                      tuning={tuning}
                      slow={slow}
                      onSlow={setSlow}
                    />
                  ) : (
                    <AppWindow
                      key={visited === null ? opened : `${opened} ${visited.nth}`}
                      size={size}
                      look={look}
                      moves={moves}
                      tuning={tuning}
                      alternatives={choices.alternatives}
                      slow={slow}
                    >
                      <VisitContext value={visited}>
                        <OrderProvider>
                          {inD1 ? (
                            <OptionApp option={option} />
                          ) : topic === "d3" ? (
                            <D3App option={activity} />
                          ) : topic === "d4" ? (
                            <PcContext value={{ has: pc }}>
                              <BotPageContext
                                value={{
                                  page: choices.page,
                                  room: choices.room,
                                  setRoom: (room) => change({ room }),
                                }}
                              >
                                <D4App option={pageOption(option)} />
                              </BotPageContext>
                            </PcContext>
                          ) : topic === "d5" ? (
                            <PcContext value={{ has: pc }}>
                              <BotPageContext
                                value={{
                                  page: choices.page,
                                  room: choices.room,
                                  setRoom: (room) => change({ room }),
                                }}
                              >
                                <ChatSwitchesContext value={choices.chat}>
                                  <D5App option={chatOption(option)} />
                                </ChatSwitchesContext>
                              </BotPageContext>
                            </PcContext>
                          ) : topic === "d7" ? (
                            <PcContext value={{ has: pc }}>
                              <BotPageContext
                                value={{
                                  page: PAGE_DECIDED,
                                  room: choices.room,
                                  setRoom: (room) => change({ room }),
                                }}
                              >
                                <ViewSwitchesContext value={choices.view}>
                                  <PlayingContext value={choices.playing}>
                                    <D7App option={viewOption(option)} />
                                  </PlayingContext>
                                </ViewSwitchesContext>
                              </BotPageContext>
                            </PcContext>
                          ) : topic === "d8" ? (
                            <PcContext value={{ has: pc }}>
                              <BotPageContext
                                value={{
                                  page: PAGE_DECIDED,
                                  room: choices.room,
                                  setRoom: (room) => change({ room }),
                                }}
                              >
                                <D8App isEarly={choices.early} />
                              </BotPageContext>
                            </PcContext>
                          ) : topic === "d6" ? (
                            <PcContext value={{ has: pc }}>
                              <D6App />
                            </PcContext>
                          ) : (
                            <D9App />
                          )}
                        </OrderProvider>
                      </VisitContext>
                    </AppWindow>
                  )}
                </div>
                {choices.panel ? (
                  <TuningPanel
                    choices={choices}
                    slow={slow}
                    onChange={change}
                    onSlow={setSlow}
                    onVisit={goTo}
                    onClose={() => change({ panel: false })}
                  />
                ) : null}
              </div>
              <NamePicker on={choices.names} />
            </div>
          </WorldProvider>
        </RightContext>
      </PresetContext>
    </ThemeContext>
  );
}
