// The windows over the page (docs/design/decisions.md, D2-7): where they're put, which one is on top, and
// whose the keyboard is. Under an open window everything is inert, so a Tab, a press and a screen reader
// stay in it. The page and each window remember the control that last had the focus in them, and get the
// focus back there once they're on top again.
import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import { readBlur, saveBlur } from "./blur";

/** The page or a window: something that has the keyboard while it's on top. */
interface Ground {
  readonly box: HTMLElement;
  /** What last had the focus in it. */
  last: HTMLElement | null;
}
interface OpenWindow extends Ground {
  readonly id: string;
  readonly close: () => void;
}

interface Windows {
  /** What a window is put into; null until it's there. */
  readonly layer: HTMLElement | null;
  /** The open windows' ids, the lowest first. */
  readonly ids: readonly string[];
  /**
   * A window is on the page: `box` is what has its content, `close` is called for Escape and a press
   * beside it. Answers the control it was opened from, and what to call when it goes.
   */
  readonly enter: (
    id: string,
    box: HTMLElement,
    close: () => void,
  ) => { control: HTMLElement | null; leave: () => void };
  /** Whether the page behind a window is blurred, which this PC remembers. */
  readonly isBlurred: boolean;
  readonly setBlurred: (on: boolean) => void;
}

const WindowsContext = createContext<Windows | null>(null);

/** The windows around the caller's part of the page. */
export function useWindows(): Windows {
  const windows = useContext(WindowsContext);
  if (windows === null) {
    throw new Error("useWindows needs a WindowsProvider around it");
  }
  return windows;
}

/** What marks the shade behind a window: a press on it closes the window. */
export const SHADE = "shade";

/** Gives the keyboard to `ground`: where it last was, or if that's gone, the page's title or the window. */
function giveFocusTo(ground: Ground) {
  if (ground.box.contains(document.activeElement)) {
    return;
  }
  ground.last?.focus({ preventScroll: true });
  if (!ground.box.contains(document.activeElement)) {
    const title = ground.box.querySelector<HTMLElement>("h1[tabindex]");
    (title ?? ground.box).focus({ preventScroll: true });
  }
}

/** The page, and the layer over it for its windows. */
export function WindowsProvider({ children }: { children: ReactNode }) {
  const [layer, setLayer] = useState<HTMLElement | null>(null);
  const [ids, setIds] = useState<readonly string[]>([]);
  const [isBlurred, setIsBlurred] = useState(readBlur);
  const page = useRef<HTMLDivElement>(null);
  const open = useRef<readonly OpenWindow[]>([]);
  const lastOnPage = useRef<HTMLElement | null>(null);

  const enter = useCallback<Windows["enter"]>((id, box, close) => {
    const control = open.current.at(-1)?.last ?? lastOnPage.current;
    const one: OpenWindow = { id, box, close, last: null };
    const say = () => setIds(open.current.map((each) => each.id));
    open.current = [...open.current, one];
    say();
    return {
      control,
      leave: () => {
        open.current = open.current.filter((each) => each !== one);
        say();
      },
    };
  }, []);

  const wasOpen = useRef(false);
  useEffect(() => {
    const top = open.current.at(-1);
    if (top !== undefined) {
      giveFocusTo(top);
    } else if (wasOpen.current && page.current !== null) {
      giveFocusTo({ box: page.current, last: lastOnPage.current });
    }
    wasOpen.current = ids.length > 0;
  }, [ids]);

  useEffect(() => {
    const onFocus = ({ target }: FocusEvent) => {
      if (!(target instanceof HTMLElement)) {
        return;
      }
      if (page.current?.contains(target) === true) {
        lastOnPage.current = target;
      }
      for (const one of open.current) {
        if (one.box.contains(target)) {
          one.last = target;
        }
      }
    };
    // What's open inside the window, a menu, has taken its own Escape by now.
    const onKey = (event: KeyboardEvent) => {
      const top = open.current.at(-1);
      if (
        top === undefined ||
        event.key !== "Escape" ||
        event.defaultPrevented ||
        event.isComposing
      ) {
        return;
      }
      event.preventDefault();
      top.close();
    };
    const onPress = ({ target }: MouseEvent) => {
      if (target instanceof HTMLElement && target.dataset.slot === SHADE) {
        open.current.at(-1)?.close();
      }
    };
    document.addEventListener("focusin", onFocus);
    document.addEventListener("keydown", onKey);
    document.addEventListener("click", onPress);
    return () => {
      document.removeEventListener("focusin", onFocus);
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("click", onPress);
    };
  }, []);

  const setBlurred = useCallback((on: boolean) => {
    saveBlur(on);
    setIsBlurred(on);
  }, []);
  const windows = useMemo<Windows>(
    () => ({ layer, ids, enter, isBlurred, setBlurred }),
    [layer, ids, enter, isBlurred, setBlurred],
  );
  return (
    <WindowsContext value={windows}>
      <div ref={page} className="flex min-h-0 flex-1 flex-col" inert={ids.length > 0}>
        {children}
      </div>
      <div
        ref={setLayer}
        data-slot="windows"
        data-blur={isBlurred ? "on" : "off"}
        className="pointer-events-none absolute inset-0 z-40"
      />
    </WindowsContext>
  );
}
