// The whole page: the prototype's bar, and under it the app window with the chosen option for the
// chosen person. Switching the option keeps the person's fake data and starts on the option's first
// screen, so the same bots can be compared three times. Another person, or Start over, makes new data.
import { useEffect, useState } from "react";
import { OptionApp } from "../d1/OptionApp";
import { WorldProvider } from "../shared/world/world";
import { AppWindow } from "./AppWindow";
import { Bar } from "./Bar";
import { useChoices } from "./choices";
import { ThemeContext } from "./theme";

export function Prototype() {
  const [choices, change] = useChoices();
  const [run, setRun] = useState(0);
  const { option, who, size, theme } = choices;

  // `.light` as well: without either class the stylesheet follows the system.
  useEffect(() => {
    const classes = document.documentElement.classList;
    classes.toggle("dark", theme === "dark");
    classes.toggle("light", theme === "light");
  }, [theme]);

  return (
    <ThemeContext value={{ theme, setTheme: (next) => change({ theme: next }) }}>
      <div className="flex h-dvh flex-col bg-desk">
        <Bar choices={choices} onChange={change} onStartOver={() => setRun((now) => now + 1)} />
        <div className="flex min-h-0 flex-1 overflow-auto">
          <WorldProvider key={`${who} ${run}`} who={who}>
            <AppWindow key={option} size={size}>
              <OptionApp option={option} />
            </AppWindow>
          </WorldProvider>
        </div>
      </div>
    </ThemeContext>
  );
}
