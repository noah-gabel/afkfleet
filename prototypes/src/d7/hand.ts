// How a person moves a picture, the same for every one of them: by dragging it, by the arrows while it has the
// focus, by + and - and the wheel where it zooms, and back to where it began.
import {
  type KeyboardEvent,
  type PointerEvent,
  type RefCallback,
  type RefObject,
  useCallback,
  useRef,
  useState,
} from "react";

/** What's moved, and how: an option's own. */
export interface Way<T> {
  home: T;
  /** The hand is `right` and `down` points from where it took hold, in a picture `wide` points wide. */
  drag: (from: T, right: number, down: number, wide: number) => T;
  /** One press of an arrow: -1, 0 or 1 each way. */
  step: (from: T, right: number, down: number) => T;
  /** Nearer by so many steps; null where there's no zoom. */
  zoom: ((from: T, nearer: number) => T) | null;
}

export interface Hand<T> {
  /** Where it is now: read by each picture. */
  at: RefObject<T & { isEased: boolean }>;
  isMoved: boolean;
  back: () => void;
  zoom: (nearer: number) => void;
  /** For the element that's taken hold of. */
  holds: {
    ref: RefCallback<HTMLElement>;
    onPointerDown: (event: PointerEvent<HTMLElement>) => void;
    onPointerMove: (event: PointerEvent<HTMLElement>) => void;
    onPointerUp: (event: PointerEvent<HTMLElement>) => void;
    onPointerCancel: (event: PointerEvent<HTMLElement>) => void;
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => void;
  };
}

const ARROWS: Readonly<Record<string, readonly [right: number, down: number]>> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};
const ZOOMS: Readonly<Record<string, number>> = { "+": 1, "=": 1, "-": -1 };

export function useHand<T extends object>(way: Way<T>): Hand<T> {
  const at = useRef({ ...way.home, isEased: false });
  const [isMoved, setMoved] = useState(false);
  const held = useRef<{ x: number; y: number; from: T } | null>(null);
  const set = useCallback((next: T, isEased: boolean) => {
    at.current = { ...next, isEased };
    setMoved(true);
  }, []);
  const { home, zoom: zooms } = way;
  const back = useCallback(() => {
    at.current = { ...home, isEased: true };
    setMoved(false);
  }, [home]);
  const zoom = useCallback(
    (nearer: number) => {
      if (zooms !== null) {
        set(zooms(at.current, nearer), true);
      }
    },
    [zooms, set],
  );
  // React's own wheel handler can't keep the page from scrolling.
  const ref = useCallback(
    (element: HTMLElement | null) => {
      if (element === null || zooms === null) {
        return;
      }
      const onWheel = (event: WheelEvent) => {
        event.preventDefault();
        zoom(-event.deltaY / 100);
      };
      element.addEventListener("wheel", onWheel, { passive: false });
      return () => element.removeEventListener("wheel", onWheel);
    },
    [zooms, zoom],
  );
  const letGo = () => {
    held.current = null;
  };
  return {
    at,
    isMoved,
    back,
    zoom,
    holds: {
      ref,
      onPointerDown: (event) => {
        if (event.button === 0) {
          event.currentTarget.setPointerCapture(event.pointerId);
          held.current = { x: event.clientX, y: event.clientY, from: at.current };
        }
      },
      onPointerMove: (event) => {
        const { current } = held;
        if (current !== null) {
          const [right, down] = [event.clientX - current.x, event.clientY - current.y];
          if (Math.abs(right) + Math.abs(down) > 1) {
            set(way.drag(current.from, right, down, event.currentTarget.clientWidth), false);
          }
        }
      },
      onPointerUp: letGo,
      onPointerCancel: letGo,
      onKeyDown: (event) => {
        const arrow = ARROWS[event.key];
        const nearer = ZOOMS[event.key];
        if (event.ctrlKey || event.altKey || event.metaKey) {
          return;
        }
        if (arrow !== undefined) {
          event.preventDefault();
          set(way.step(at.current, ...arrow), true);
        } else if (nearer !== undefined && zooms !== null) {
          event.preventDefault();
          zoom(nearer);
        } else if (event.key === "Home") {
          event.preventDefault();
          back();
        }
      },
    },
  };
}
