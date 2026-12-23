// A sheet: a panel from the window's right edge over the app, which is held still under it. Escape,
// the shade and Close end it, and the control that opened it gets the focus back (AppWindow). A sheet
// opened from another one covers it: the lower one stands still too, and gets the focus back after.
import { XIcon } from "lucide-react";
import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { useAppWindow } from "../frame/window";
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
    <div className="pointer-events-auto absolute inset-0 flex justify-end" inert={covered}>
      <button
        type="button"
        tabIndex={-1}
        aria-hidden="true"
        onClick={onClose}
        className="absolute inset-0 cursor-default bg-scrim"
      />
      <div
        ref={panel}
        role="dialog"
        data-name={name}
        aria-modal="true"
        aria-labelledby={titleId}
        tabIndex={-1}
        className={cx(
          "relative flex w-full motion-sheet flex-col border-l bg-background text-foreground shadow-xl outline-none",
          // A strip behind its right edge: a spring swings a little past it.
          "after:absolute after:inset-y-0 after:left-full after:w-10 after:bg-background",
          wide ? "max-w-lg" : "max-w-sm",
        )}
      >
        <div className="flex items-center gap-2 border-b py-2 pr-2 pl-4">
          <h2 id={titleId} className="text-base font-semibold">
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
          <div className="flex shrink-0 items-center gap-2 border-t bg-card px-4 py-3">
            <CoverContext value={cover}>{footer}</CoverContext>
          </div>
        )}
      </div>
    </div>,
    layer,
  );
}
