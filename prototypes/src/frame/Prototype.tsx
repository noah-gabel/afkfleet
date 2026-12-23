// The whole page: the prototype's bar, and under it the app window with the chosen option for the
// chosen person. D1's options share one fake world, so the same bots can be compared five times. D3's
// each start from the same state: switching the option there starts over, as another person or Start over
// does in both topics.
import { useCallback, useEffect, useState } from "react";
import { OptionApp } from "../d1/OptionApp";
import { D3App } from "../d3/D3App";
import { startActivity } from "../d3/start";
import { seed } from "../shared/world/seed";
import { WorldProvider } from "../shared/world/world";
import { AppWindow } from "./AppWindow";
import { Bar } from "./Bar";
import { activityOption, SPEEDS, useChoices } from "./choices";
import { NamePicker } from "./NamePicker";
import { PresetContext } from "./preset";
import { TuningPanel } from "./TuningPanel";
import { ThemeContext } from "./theme";

export function Prototype() {
  const [choices, change] = useChoices();
  const { topic, option, who, size, theme, preset, time } = choices;
  // A number for each start: the same person's data can be made again.
  const [run, setRun] = useState(0);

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
  // biome-ignore lint/correctness/useExhaustiveDependencies: so is coming back from the other topic
  const startD3 = useCallback(() => startActivity(who, activity), [who, run, activity, inD1]);
  return (
    <ThemeContext value={{ theme, setTheme: (next) => change({ theme: next }) }}>
      <PresetContext
        value={{
          on: inD1 || preset === "on",
          setOn: (on) => change({ preset: on ? "on" : "off" }),
        }}
      >
        <WorldProvider
          starts={{ d1: startD1, d3: startD3 }}
          at={inD1 ? "d1" : "d3"}
          speed={inD1 ? SPEEDS.real : SPEEDS[time]}
        >
          <div className="flex h-dvh flex-col bg-desk">
            <Bar choices={choices} onChange={change} onStartOver={() => setRun((now) => now + 1)} />
            <div className="flex min-h-0 flex-1">
              <div className="flex min-w-0 flex-1 overflow-auto">
                <AppWindow
                  key={`${topic} ${option} ${who} ${run}`}
                  size={size}
                  tuning={choices.tuning}
                >
                  {inD1 ? <OptionApp option={option} /> : <D3App option={activity} />}
                </AppWindow>
              </div>
              {choices.panel ? (
                <TuningPanel
                  tuning={choices.tuning}
                  theme={theme}
                  onChange={(tuning) => change({ tuning })}
                  onTheme={(next) => change({ theme: next })}
                  onClose={() => change({ panel: false })}
                />
              ) : null}
            </div>
            <NamePicker on={choices.names} />
          </div>
        </WorldProvider>
      </PresetContext>
    </ThemeContext>
  );
}
