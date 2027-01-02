// A window of the app: a sheet at the right edge, over the page, for what somebody picks or sets up
// (docs/design/decisions.md, D2-7). What only needs a yes is asked in its place instead (Confirm.tsx).
//
// It's there while its parent renders it, and `onClose` asks the parent to stop: its X, Escape and a press
// beside it call that. Everything else it does is the frame's (../frame/windows.tsx).
import { XIcon } from "lucide-react";
import { type ReactNode, useId, useLayoutEffect, useRef } from "react";
import { createPortal } from "react-dom";

import { SHADE, useWindows } from "../frame/windows";
import { open } from "../motion/open";
import { Badge } from "./Badge";
import { Button } from "./Button";
import { cx } from "./cx";

export function Sheet({
  title,
  mark,
  onClose,
  wide = false,
  secret = false,
  footer,
  children,
}: {
  title: string;
  /** A small label beside the title. */
  mark?: string;
  onClose: () => void;
  wide?: boolean;
  /** It shows a secret: it closes at once, and nothing of it is seen any longer. */
  secret?: boolean;
  /** Its buttons, which stay while the rest scrolls: the main one last and filled, "Cancel" before it. */
  footer?: ReactNode;
  children: ReactNode;
}) {
  const { layer, ids, enter } = useWindows();
  const id = useId();
  const around = useRef<HTMLDivElement>(null);
  const shade = useRef<HTMLDivElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const latest = useRef(onClose);
  useLayoutEffect(() => {
    latest.current = onClose;
  });
  useLayoutEffect(() => {
    if (layer === null || around.current === null || panel.current === null) {
      return;
    }
    const { control, leave } = enter(id, panel.current, () => latest.current());
    const close = open({
      around: around.current,
      panel: panel.current,
      shade: shade.current,
      control,
      isSecret: secret,
    });
    return () => {
      close();
      leave();
    };
  }, [layer, enter, id, secret]);
  if (layer === null) {
    return null;
  }
  return createPortal(
    <div
      ref={around}
      inert={ids.includes(id) && ids.at(-1) !== id}
      className="pointer-events-auto absolute inset-0 flex justify-end"
    >
      <div ref={shade} data-slot={SHADE} className="absolute inset-0 surface-behind" />
      <div
        ref={panel}
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${id}title`}
        tabIndex={-1}
        className={cx(
          "relative m-3 flex w-full flex-col overflow-hidden surface-sheet outline-none",
          wide ? "max-w-sheet-wide" : "max-w-sheet",
        )}
      >
        <div className="flex items-center gap-2 border-b py-2 pr-2 pl-4">
          <h2 id={`${id}title`} className="type-section">
            {title}
          </h2>
          {mark === undefined ? null : <Badge>{mark}</Badge>}
          <Button
            variant="ghost"
            size="icon"
            aria-label="Close"
            onClick={onClose}
            // It takes a press up to the corner of the sheet, also while that still comes.
            className="relative ml-auto after:absolute after:-inset-3"
          >
            <XIcon aria-hidden />
          </Button>
        </div>
        {/* Longer than the sheet and with nothing to press in it, it's a stop of the Tab key itself. */}
        <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4 [--focus-offset:-2px]">
          {children}
        </div>
        {footer === undefined ? null : (
          <div className="flex items-center justify-end gap-2 border-t px-4 py-3">{footer}</div>
        )}
      </div>
    </div>,
    layer,
  );
}
