// A card that gets higher or lower because of what's in it: its edge goes there with its neighbours
// instead of jumping. For as long as that takes, its ground is a layer of its own behind what's in it,
// stretched from the height it had; the card's own is hidden meanwhile. The card has `relative`.
import { type RefObject, useLayoutEffect } from "react";
import { displace, drive } from "./engine";
import { mannerOf } from "./styles";

const GROUND = "ground";

/** The layer behind what's in `card`, as its ground is now. */
function layOut(card: HTMLElement): HTMLElement {
  const ground = document.createElement("span");
  ground.setAttribute("aria-hidden", "true");
  ground.dataset.ghost = "";
  ground.dataset.motion = GROUND;
  ground.className = [...card.classList].filter((name) => name.startsWith("surface-")).join(" ");
  Object.assign(ground.style, {
    position: "absolute",
    margin: "0",
    zIndex: "-1",
    top: `${-card.clientTop}px`,
    left: `${-card.clientLeft}px`,
    transformOrigin: "top",
    pointerEvents: "none",
  });
  Object.assign(card.style, {
    isolation: "isolate",
    backgroundColor: "transparent",
    borderColor: "transparent",
    boxShadow: "none",
  });
  card.prepend(ground);
  return ground;
}

function pickUp(card: HTMLElement, ground: HTMLElement) {
  ground.remove();
  for (const property of ["isolation", "backgroundColor", "borderColor", "boxShadow"] as const) {
    card.style[property] = "";
  }
}

export function useGround(card: RefObject<HTMLElement | null>) {
  useLayoutEffect(() => {
    const element = card.current;
    if (element === null) {
      return;
    }
    let before: { width: number; height: number } | null = null;
    let ground: HTMLElement | null = null;
    // It's told after the layout and before anything is painted.
    const watch = new ResizeObserver(() => {
      const now = { width: element.offsetWidth, height: element.offsetHeight };
      const was = before;
      before = now;
      if (ground !== null) {
        Object.assign(ground.style, { width: `${now.width}px`, height: `${now.height}px` });
      }
      // Another width is the window or the column: that's laid out step by step anyway.
      if (was === null || was.width !== now.width || was.height === now.height) {
        return;
      }
      const manner = mannerOf(element);
      if (manner.reduced || was.height === 0 || now.height === 0) {
        return;
      }
      if (ground === null) {
        ground = layOut(element);
        Object.assign(ground.style, { width: `${now.width}px`, height: `${now.height}px` });
      }
      const layer = ground;
      displace(layer, { tall: was.height / now.height });
      const far = Math.abs(was.height - now.height);
      drive(layer, { scaleY: { spring: manner.spring("room", 1, far) } }, () => {
        pickUp(element, layer);
        ground = null;
      });
    });
    watch.observe(element);
    return () => {
      watch.disconnect();
      if (ground !== null) {
        pickUp(element, ground);
      }
    };
  }, [card]);
}
