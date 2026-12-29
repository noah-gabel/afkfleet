// What the app window gives the app inside it: a layer over the app for sheets, and one tip and one
// note at a time. All of them stay inside the window, as in the real app.
import {
  createContext,
  type FocusEvent,
  type PointerEvent,
  type RefObject,
  useContext,
} from "react";

/** The side of a control its tip stands on. */
export type TipSide = "right" | "top" | "bottom";

export interface AppWindowTools {
  /** Where a sheet renders. Null until the window is on the page. */
  layer: HTMLElement | null;
  /**
   * In the motion lab, the control its small sheet comes from: three of them open at once there, so none
   * takes the focus or the keys. Null in the app.
   */
  stage: RefObject<HTMLElement | null> | null;
  /** Whether the window is a small one. */
  compact: boolean;
  /** Holds the app still under a sheet; the answer lets it go again. */
  hold: () => () => void;
  showTip: (label: string, control: Element, side: TipSide) => void;
  hideTip: () => void;
  /** Says `text` for a few seconds: at the window's bottom, or over the head of the chat's lines. */
  note: (text: string, over?: "stream") => void;
}

export const AppWindowContext = createContext<AppWindowTools>({
  layer: null,
  stage: null,
  compact: false,
  hold: () => () => {},
  showTip: () => {},
  hideTip: () => {},
  note: () => {},
});

/** The window's tools. */
export function useAppWindow() {
  return useContext(AppWindowContext);
}

/** Whether the app's window is a small one, where everything stands closer. */
export function useIsCompact(): boolean {
  return useAppWindow().compact;
}

/**
 * Whether `event` takes place outside `box`, which then closes. The prototype's own bar and panel don't
 * count: one can tune what's open.
 */
export function leaves(event: Event, box: Element | null): boolean {
  const { target } = event;
  return (
    target instanceof Element &&
    box?.contains(target) !== true &&
    target.closest(
      '[data-slot="prototype-bar"], [data-slot="tuning-panel"], [data-slot="pretended-game"]',
    ) === null
  );
}

/** What a control does that isn't built: it says so. */
export const NOT_HERE = "Not part of this prototype.";

/**
 * The handlers that name an icon-only control, on hover and on keyboard focus. The control still
 * needs its own accessible name; the tip is only seen.
 */
export function useTip() {
  const { showTip, hideTip } = useAppWindow();
  return (label: string, side: TipSide = "right") => ({
    onPointerEnter: (event: PointerEvent) => showTip(label, event.currentTarget, side),
    onPointerLeave: hideTip,
    onFocus: (event: FocusEvent) => {
      if (event.currentTarget.matches(":focus-visible")) {
        showTip(label, event.currentTarget, side);
      }
    },
    onBlur: hideTip,
  });
}
