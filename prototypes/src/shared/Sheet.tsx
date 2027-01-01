// A sheet: a panel at the window's right edge over the app, which is held still under it. It opens out of
// the control that was pressed and closes back into it. Escape, the shade and Close end it at once, also
// while it still opens, and the control that opened it gets the focus back (AppWindow). A sheet opened
// from another one covers it: the lower one stands still too, and gets the focus back after. One that
// takes another's place crossfades with it.
import { XIcon } from "lucide-react";
import {
  type ComponentType,
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { useAppWindow } from "../frame/window";
import { grow } from "./motion/grow";
import { sourceNow } from "./motion/pressed";
import { Badge, Button, cx, OffContext } from "./ui";
import { isLost } from "./world/facts";
import { useWorld } from "./world/world";

/** Where `element` stands in `box` once nothing moves any more: its layout doesn't know of the motion. */
function restingIn(box: HTMLElement, element: HTMLElement): { left: number; top: number } {
  let { left, top } = box.getBoundingClientRect();
  let one: Element | null = element;
  while (one instanceof HTMLElement && one !== box) {
    const outer: Element | null = one.offsetParent;
    left += one.offsetLeft + (outer === box ? 0 : (outer?.clientLeft ?? 0));
    top += one.offsetTop + (outer === box ? 0 : (outer?.clientTop ?? 0));
    one = outer;
  }
  return { left, top };
}

/** Covers the sheet around it while another one is open over it; the answer uncovers it. */
const CoverContext = createContext<() => () => void>(() => () => {});

interface SheetParts {
  /** What this sheet is called (`data-name`), for whoever talks about it. */
  name: string;
  title: string;
  /** A small remark beside the title. */
  mark?: string;
  onClose: () => void;
  wide?: boolean;
  /** It shows a secret: it closes at once, with no fade and nothing of it left on the page (D2-7). */
  secret?: boolean;
  /** What it does happens on this PC alone: it goes on while the fleet is out of reach. */
  local?: boolean;
  /** What stays at the sheet's foot while the rest scrolls. */
  footer?: ReactNode;
  children: ReactNode;
}

/**
 * D6: what draws the first sheet inside it as a page of its own, not over the app: a guide's pages are made
 * of the same sheets. One that's opened from there is a sheet again.
 */
export const PageContext = createContext<ComponentType<SheetParts> | null>(null);

export function Sheet(parts: SheetParts) {
  const Page = useContext(PageContext);
  return Page === null ? (
    <OverTheApp {...parts} />
  ) : (
    <PageContext value={null}>
      <Page {...parts} />
    </PageContext>
  );
}

function OverTheApp({
  name,
  title,
  mark,
  onClose,
  wide = false,
  secret = false,
  local = false,
  footer,
  children,
}: SheetParts) {
  const isOff = isLost(useWorld().world) && !local;
  const { layer, hold } = useAppWindow();
  const around = useRef<HTMLDivElement>(null);
  const behind = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const cross = useRef<HTMLButtonElement>(null);
  const titleId = useId();
  const coverBelow = useContext(CoverContext);
  const [covered, setCovered] = useState(false);
  const opener = useRef<Element | null>(null);
  const cover = useCallback(() => {
    opener.current = document.activeElement;
    setCovered(true);
    return () => setCovered(false);
  }, []);
  // Before the focus moves into it: until then the control that opened it can still be told.
  useLayoutEffect(() => {
    const [box, sheet] = [around.current, panel.current];
    if (layer === null || box === null || sheet === null) {
      return;
    }
    return grow({
      name,
      around: box,
      panel: sheet,
      isSheet: true,
      shade: behind.current,
      source: sourceNow(),
      secret,
    });
  }, [layer, name, secret]);
  // This too, and before a step inside takes it: the control that opened the sheet gets it back at the end.
  useLayoutEffect(() => {
    const release = hold();
    const uncover = coverBelow();
    return () => {
      uncover();
      release();
    };
  }, [hold, coverBelow]);
  useEffect(() => {
    // A field that's the first thing to do there took it already.
    if (panel.current?.contains(document.activeElement) !== true) {
      panel.current?.focus({ preventScroll: true });
    }
  }, []);
  // While the sheet still comes, its × moves under the pointer. A press where × will be is a press on it.
  useEffect(() => {
    const [box, sheet, button] = [around.current, panel.current, cross.current];
    if (layer === null || box === null || sheet === null || button === null) {
      return;
    }
    const onPress = ({ target, clientX, clientY }: MouseEvent) => {
      const isMoving = sheet.style.transform !== "";
      if (!isMoving || (target instanceof Element && target.closest("button, input, select"))) {
        return;
      }
      const place = restingIn(box, button);
      const x = clientX - place.left;
      const y = clientY - place.top;
      if (x >= 0 && y >= 0 && x <= button.offsetWidth && y <= button.offsetHeight) {
        onClose();
      }
    };
    box.addEventListener("click", onPress);
    return () => box.removeEventListener("click", onPress);
  }, [onClose, layer]);
  // Uncovered again: the control that opened the other sheet has the focus, or this sheet itself.
  useEffect(() => {
    if (!covered && opener.current !== null) {
      const back = opener.current;
      opener.current = null;
      if (document.activeElement === document.body) {
        (back instanceof HTMLElement && back.isConnected ? back : panel.current)?.focus({
          preventScroll: true,
        });
      }
    }
  }, [covered]);
  useEffect(() => {
    if (covered) {
      return;
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented) {
        event.preventDefault();
        // A field hands on what was typed when it's left, and this leaves it.
        if (
          document.activeElement instanceof HTMLElement &&
          panel.current?.contains(document.activeElement) === true
        ) {
          document.activeElement.blur();
        }
        onClose();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose, covered]);
  if (layer === null) {
    return null;
  }
  return createPortal(
    <div
      ref={around}
      className="pointer-events-auto absolute inset-0 flex justify-end"
      inert={covered}
    >
      <button
        ref={behind}
        type="button"
        data-name="sheet-shade"
        tabIndex={-1}
        aria-hidden="true"
        onClick={onClose}
        className="absolute inset-0 cursor-default surface-behind"
      />
      <div
        ref={panel}
        role="dialog"
        data-name={name}
        aria-modal="true"
        aria-labelledby={titleId}
        tabIndex={-1}
        className={cx(
          "relative flex w-full overflow-hidden surface-sheet outline-none",
          wide
            ? "max-w-[max(32rem,calc(var(--spacing)*128))]"
            : "max-w-[max(24rem,calc(var(--spacing)*96))]",
        )}
      >
        <div className="flex min-w-0 flex-1 flex-col">
          <div className="flex items-center gap-2 py-2 pr-2 pl-4 shadow-[0_1px_0_var(--border)]">
            <h2 id={titleId} className="type-section">
              {title}
            </h2>
            {mark === undefined ? null : <Badge>{mark}</Badge>}
            <Button
              ref={cross}
              variant="ghost"
              size="icon"
              aria-label="Close"
              onClick={onClose}
              // It takes the press up to the sheet's corner, also while the sheet still comes.
              className="relative ml-auto after:absolute after:-inset-2"
            >
              <XIcon aria-hidden />
            </Button>
          </div>
          {/* Longer than the sheet and with nothing to press in it, it's a stop of the Tab key itself. */}
          <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4 -outline-offset-2">
            <OffContext value={isOff}>
              <CoverContext value={cover}>{children}</CoverContext>
            </OffContext>
          </div>
          {footer === undefined ? null : (
            <div className="flex shrink-0 items-center gap-2 border-t bg-sheet px-4 py-3">
              <OffContext value={isOff}>
                <CoverContext value={cover}>{footer}</CoverContext>
              </OffContext>
            </div>
          )}
        </div>
      </div>
    </div>,
    layer,
  );
}
