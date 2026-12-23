// A sheet: a panel from the window's right edge over the app, which is held still under it. Escape,
// the shade and Close end it, and the control that opened it gets the focus back (AppWindow).
import { XIcon } from "lucide-react";
import { type ReactNode, useEffect, useId, useRef } from "react";
import { createPortal } from "react-dom";
import { useAppWindow } from "../frame/window";
import { Badge, Button } from "./ui";

export function Sheet({
  title,
  mark,
  onClose,
  children,
}: {
  title: string;
  /** A small remark beside the title. */
  mark?: string;
  onClose: () => void;
  children: ReactNode;
}) {
  const { layer, hold } = useAppWindow();
  const panel = useRef<HTMLDivElement>(null);
  const titleId = useId();
  useEffect(() => {
    const release = hold();
    panel.current?.focus({ preventScroll: true });
    return release;
  }, [hold]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        onClose();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose]);
  if (layer === null) {
    return null;
  }
  return createPortal(
    <div className="pointer-events-auto absolute inset-0 flex justify-end">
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
        aria-modal="true"
        aria-labelledby={titleId}
        tabIndex={-1}
        className="relative flex w-full max-w-sm animate-sheet flex-col border-l bg-background text-foreground shadow-xl outline-none"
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
        <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4">{children}</div>
      </div>
    </div>,
    layer,
  );
}
