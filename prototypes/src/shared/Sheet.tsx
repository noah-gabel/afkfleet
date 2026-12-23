// A sheet: a panel at the window's right edge over the app, which is held still under it. It grows out of
// the control that opened it and shrinks back into it. Escape, the shade and Close end it at once, also
// while it still grows, and the control that opened it gets the focus back (AppWindow). A sheet opened
// from another one covers it: the lower one stands still too, and gets the focus back after. One that
// takes another's place crossfades with it.
import { XIcon } from "lucide-react";
import {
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
import { growIn, growOut, sourceNow, takeOver } from "./motion/grow";
import { Badge, Button, cx } from "./ui";

/** Covers the sheet around it while another one is open over it; the answer uncovers it. */
const CoverContext = createContext<() => () => void>(() => () => {});

export function Sheet({
  name,
  title,
  mark,
  onClose,
  wide = false,
  footer,
  children,
}: {
  /** What this sheet is called (`data-name`), for whoever talks about it. */
  name: string;
  title: string;
  /** A small remark beside the title. */
  mark?: string;
  onClose: () => void;
  wide?: boolean;
  /** What stays at the sheet's foot while the rest scrolls. */
  footer?: ReactNode;
  children: ReactNode;
}) {
  const { layer, hold } = useAppWindow();
  const around = useRef<HTMLDivElement>(null);
  const behind = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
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
    const [box, shade, sheet] = [around.current, behind.current, panel.current];
    if (layer === null || box === null || shade === null || sheet === null) {
      return;
    }
    const before = takeOver(name, box);
    const source = before?.source ?? sourceNow();
    if (before?.swap === true) {
      growIn(sheet, null, source, "fade", { ...before.seen, panel: "0", inside: "1" });
    } else {
      growIn(sheet, shade, source, "sheet", before?.seen);
    }
    return () => growOut({ name, around: box, panel: sheet, behind: shade, source, time: "sheet" });
  }, [layer, name]);
  useEffect(() => {
    const release = hold();
    const uncover = coverBelow();
    panel.current?.focus({ preventScroll: true });
    return () => {
      uncover();
      release();
    };
  }, [hold, coverBelow]);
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
          "relative flex w-full flex-col overflow-hidden surface-sheet outline-none",
          wide ? "max-w-lg" : "max-w-sm",
        )}
      >
        <div className="flex items-center gap-2 py-2 pr-2 pl-4 shadow-[0_1px_0_var(--border)]">
          <h2 id={titleId} className="type-section">
            {title}
          </h2>
          {mark === undefined ? null : <Badge>{mark}</Badge>}
          <Button
            variant="ghost"
            size="icon"
            aria-label="Close"
            onClick={onClose}
            className="ml-auto"
          >
            <XIcon aria-hidden />
          </Button>
        </div>
        <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4">
          <CoverContext value={cover}>{children}</CoverContext>
        </div>
        {footer === undefined ? null : (
          <div className="flex shrink-0 items-center gap-2 border-t bg-sheet px-4 py-3">
            <CoverContext value={cover}>{footer}</CoverContext>
          </div>
        )}
      </div>
    </div>,
    layer,
  );
}
