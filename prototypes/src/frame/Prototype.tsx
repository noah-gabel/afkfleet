// The whole page: the prototype's bar, the task that's being tried, what's pretended outside the app, and under
// them the app's window. Each of the three people who can look at it has a fleet of their own to play with, which
// stays as it is while another one looks.
import { useCallback, useEffect, useMemo, useState } from "react";
import { App } from "../app/App";
import { startApp, startTask } from "../app/start";
import { MakingContext } from "../d10/making";
import { resetShelf } from "../d10/shelf";
import { OrderProvider } from "../shared/order";
import { usePixels } from "../shared/pictures/Pixels";
import type { Persona } from "../shared/world/types";
import { WorldProvider } from "../shared/world/world";
import { resetNow } from "../today/now";
import { AppWindow } from "./AppWindow";
import { Bar } from "./Bar";
import { type Choices, SPEEDS, useChoices } from "./choices";
import { DataContext } from "./data";
import { BLUR } from "./looks";
import { NamePicker } from "./NamePicker";
import { Outside } from "./Outside";
import { RoomContext } from "./page";
import { PcContext } from "./pc";
import { RightContext } from "./rights";
import { TaskStrip } from "./TaskStrip";
import { TuningPanel } from "./TuningPanel";
import { TASKS, type TaskId } from "./tasks";
import { ThemeContext, useIsDark } from "./theme";

/** How a person's app began: how often it did, and for which task. */
interface Begun {
  run: number;
  task: TaskId | null;
}

/** How long "Try again" takes, in real milliseconds. */
const AGAIN_MS = 1_200;

export function Prototype() {
  const [choices, setChoices] = useChoices();
  const { who, role, size, theme, time, tuning, pc, draws, room, data, task } = choices;
  usePixels();
  const [begun, setBegun] = useState<Readonly<Record<Persona, Begun>>>(() => {
    const first = (one: Persona): Begun => ({
      run: 0,
      task: task !== null && TASKS[task].who === one ? task : null,
    });
    return { new: first("new"), user: first("user"), admin: first("admin") };
  });
  /** Starts the app anew for `one`, for a task or without. */
  const begin = (one: Persona, next: TaskId | null) => {
    resetShelf();
    resetNow();
    setBegun((now) => ({ ...now, [one]: { run: now[one].run + 1, task: next } }));
  };
  const openTask = (next: TaskId | null) => {
    if (next === null) {
      setChoices({ task: null });
      return;
    }
    const { who: person } = TASKS[next];
    begin(person, next);
    setChoices({ task: next, who: person, room: null, right: "manage", data: "here" });
  };
  const change = (some: Partial<Choices>) => {
    if (some.task != null) {
      openTask(some.task);
      return;
    }
    setChoices(some);
  };

  // How many times slower the motions go, to look at them; not a setting anybody hands on.
  const [slow, setSlow] = useState(1);

  // `.light` as well: without either class the stylesheet follows the system.
  const isDark = useIsDark(theme);
  useEffect(() => {
    const classes = document.documentElement.classList;
    classes.toggle("dark", isDark);
    classes.toggle("light", !isDark);
  }, [isDark]);

  // "Try again" after something didn't come: it's on its way for a moment, and then it's there.
  const [isAsked, setAsked] = useState(false);
  useEffect(() => {
    if (!isAsked) {
      return;
    }
    const timer = window.setTimeout(() => {
      setAsked(false);
      setChoices({ data: "here" });
    }, AGAIN_MS);
    return () => window.clearTimeout(timer);
  }, [isAsked, setChoices]);
  const shownData = useMemo(
    () => ({ is: isAsked ? ("loading" as const) : data, again: () => setAsked(true) }),
    [isAsked, data],
  );

  const start = ({ task: of }: Begun, one: Persona) =>
    of === null ? startApp(one, role) : startTask(of);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only these make a new world
  const startNew = useCallback(() => start(begun.new, "new"), [begun.new, role]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: as above
  const startUser = useCallback(() => start(begun.user, "user"), [begun.user]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: as above
  const startAdmin = useCallback(() => start(begun.admin, "admin"), [begun.admin]);
  return (
    <ThemeContext
      value={{
        theme,
        setTheme: (next) => setChoices({ theme: next }),
        blur: tuning.blur > 0,
        setBlur: (on) => setChoices({ tuning: { ...tuning, blur: on ? BLUR : 0 } }),
      }}
    >
      <RightContext value={choices.right}>
        <WorldProvider
          starts={{ new: startNew, user: startUser, admin: startAdmin }}
          at={who}
          speed={SPEEDS[time]}
        >
          <div className="flex h-dvh flex-col bg-desk">
            <Bar
              choices={choices}
              onChange={change}
              onStartOver={() => {
                begin(who, task);
                setChoices({ room: null, data: "here" });
              }}
            />
            {task === null ? null : <TaskStrip task={task} onTask={openTask} />}
            <Outside />
            <div className="flex min-h-0 flex-1">
              {/* Apart, so nothing of the app lies over a menu of the bar. */}
              <div className="isolate flex min-w-0 flex-1 overflow-auto">
                <AppWindow
                  key={`${who} ${who === "new" ? role : ""} ${begun[who].run}`}
                  size={size}
                  tuning={tuning}
                  slow={slow}
                >
                  <PcContext value={{ has: pc, draws }}>
                    <RoomContext value={{ room, setRoom: (next) => setChoices({ room: next }) }}>
                      <DataContext value={shownData}>
                        <OrderProvider>
                          <MakingContext value={choices.make}>
                            <App />
                          </MakingContext>
                        </OrderProvider>
                      </DataContext>
                    </RoomContext>
                  </PcContext>
                </AppWindow>
              </div>
              {choices.panel ? (
                <TuningPanel
                  choices={choices}
                  slow={slow}
                  onChange={change}
                  onSlow={setSlow}
                  onClose={() => setChoices({ panel: false })}
                />
              ) : null}
            </div>
            <NamePicker on={choices.names} />
          </div>
        </WorldProvider>
      </RightContext>
    </ThemeContext>
  );
}
