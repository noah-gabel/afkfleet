// The whole page: the prototype's bar, and under it the app window with the chosen option for the
// chosen person. D1's options share one fake world, so the same bots can be compared five times. D3's
// each start from the same state: switching the option there starts over, as another person or Start over
// does in every topic. So do D6's. D9 is one thing, without options.
import { useCallback, useEffect, useState } from "react";
import { OptionApp } from "../d1/OptionApp";
import { D3App } from "../d3/D3App";
import { startActivity } from "../d3/start";
import { D6App } from "../d6/D6App";
import { startSetup } from "../d6/start";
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
import { activityOption, SPEEDS, setupOption, useChoices } from "./choices";
import { LookQuestion } from "./LookQuestion";
import { BLUR, designedOf, type LookId } from "./looks";
import { NamePicker } from "./NamePicker";
import { PcContext } from "./pc";
import { PresetContext } from "./preset";
import { RightContext } from "./rights";
import { TuningPanel } from "./TuningPanel";
import { ThemeContext } from "./theme";
import { changedFrom } from "./tuning";

export function Prototype() {
  const [choices, change] = useChoices();
  const { topic, option, look, moves, who, size, theme, preset, time, tuning } = choices;
  usePixels();
  // A number for each start: the same person's data can be made again.
  const [run, setRun] = useState(0);
  // The app that's open: another one of these starts on its own first screen.
  const { role, pc, instance } = choices;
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
  const visited = visit?.app === opened ? visit : null;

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
  const setup = setupOption(option);
  // biome-ignore lint/correctness/useExhaustiveDependencies: each option starts from the same state
  const startD6 = useCallback(() => startSetup(who, role, setup), [who, role, run, setup, topic]);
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
            starts={{ d1: startD1, d3: startD3, d6: startD6, d9: startD9 }}
            at={topic}
            speed={inD1 ? SPEEDS.real : SPEEDS[time]}
          >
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
                onStartOver={() => setRun((now) => now + 1)}
              />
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
                          ) : topic === "d6" ? (
                            <PcContext
                              value={{
                                has: pc,
                                way: instance,
                                option: setup,
                                first: choices.first,
                              }}
                            >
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
