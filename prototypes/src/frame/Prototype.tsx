// The whole page: the prototype's bar, and under it the app window with the chosen option for the
// chosen person. D1's options share one fake world, so the same bots can be compared five times; each of
// D3's has a world of its own (d3/start.ts says why). Another person, or Start over, makes new data.
import { useCallback, useEffect, useState } from "react";
import { OptionApp } from "../d1/OptionApp";
import { D3App } from "../d3/D3App";
import { startActivity } from "../d3/start";
import { seed } from "../shared/world/seed";
import { WorldProvider } from "../shared/world/world";
import { AppWindow } from "./AppWindow";
import { Bar } from "./Bar";
import { activityOption, useChoices } from "./choices";
import { PresetContext } from "./preset";
import { ThemeContext } from "./theme";

export function Prototype() {
  const [choices, change] = useChoices();
  const [run, setRun] = useState(0);
  const { topic, option, who, size, theme, preset } = choices;

  // `.light` as well: without either class the stylesheet follows the system.
  useEffect(() => {
    const classes = document.documentElement.classList;
    classes.toggle("dark", theme === "dark");
    classes.toggle("light", theme === "light");
  }, [theme]);

  const start = useCallback(
    () => ({
      d1: seed(who),
      a: startActivity(who, "a"),
      b: startActivity(who, "b"),
      c: startActivity(who, "c"),
    }),
    [who],
  );
  const inD1 = topic === "d1";
  const activity = activityOption(option);
  return (
    <ThemeContext value={{ theme, setTheme: (next) => change({ theme: next }) }}>
      <PresetContext
        value={{
          on: inD1 || preset === "on",
          setOn: (on) => change({ preset: on ? "on" : "off" }),
        }}
      >
        <div className="flex h-dvh flex-col bg-desk">
          <Bar choices={choices} onChange={change} onStartOver={() => setRun((now) => now + 1)} />
          <div className="flex min-h-0 flex-1 overflow-auto">
            <WorldProvider key={`${who} ${run}`} start={start} at={inD1 ? "d1" : activity}>
              <AppWindow key={`${topic} ${option}`} size={size}>
                {inD1 ? <OptionApp option={option} /> : <D3App option={activity} />}
              </AppWindow>
            </WorldProvider>
          </div>
        </div>
      </PresetContext>
    </ThemeContext>
  );
}
