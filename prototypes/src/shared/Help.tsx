// The "?" beside something: what would be a paragraph in the way opens from it and goes again. It stands in the
// window's own layer, so neither a list nor a sheet cuts it off, and it never leaves the window.
import { CircleHelpIcon } from "lucide-react";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { leaves, useAppWindow } from "../frame/window";
import { useGrowth } from "./motion/useGrowth";
import { Button } from "./ui";

/** How far it stays from the window's edges, and from its "?". */
const EDGE = 12;
const GAP = 6;

export function Help({
  about,
  children,
}: {
  /** What it explains, for its name: "Who may use it". */
  about: string;
  children: ReactNode;
}) {
  const [isOpen, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => setOpen(false), []);
  return (
    <>
      <Button
        ref={button}
        data-name="help"
        variant="ghost"
        size="icon-sm"
        aria-label={`About: ${about}`}
        aria-expanded={isOpen}
        onClick={() => setOpen(!isOpen)}
        className="text-muted-foreground"
      >
        <CircleHelpIcon aria-hidden />
      </Button>
      {isOpen ? (
        <Words button={button} onClose={close}>
          {children}
        </Words>
      ) : null}
    </>
  );
}

function Words({
  button,
  onClose,
  children,
}: {
  button: React.RefObject<HTMLButtonElement | null>;
  onClose: () => void;
  children: ReactNode;
}) {
  const { layer } = useAppWindow();
  const box = useRef<HTMLDivElement | null>(null);
  const id = useId();
  const growth = useGrowth<HTMLDivElement>("help", button);
  const [at, setAt] = useState<{ left: number; top: number } | null>(null);
  useLayoutEffect(() => {
    const [words, frame, from] = [
      box.current,
      layer?.getBoundingClientRect(),
      button.current?.getBoundingClientRect(),
    ];
    if (words === null || frame === undefined || from === undefined) {
      return;
    }
    const { offsetWidth: width, offsetHeight: height } = words;
    const below = from.bottom - frame.top + GAP;
    const left = from.left - frame.left + from.width / 2 - width / 2;
    setAt({
      left: Math.max(EDGE, Math.min(left, frame.width - width - EDGE)),
      top:
        below + height + EDGE <= frame.height
          ? below
          : Math.max(EDGE, from.top - frame.top - GAP - height),
    });
  }, [layer, button]);
  useEffect(() => {
    const onPress = (event: Event) => {
      const isButton = event.target instanceof Node && button.current?.contains(event.target);
      if (!isButton && leaves(event, box.current)) {
        onClose();
      }
    };
    // Before a sheet hears of it: Escape closes the words alone.
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        onClose();
        button.current?.focus();
      }
    };
    document.addEventListener("pointerdown", onPress);
    document.addEventListener("wheel", onPress);
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("pointerdown", onPress);
      document.removeEventListener("wheel", onPress);
      document.removeEventListener("keydown", onKey, true);
    };
  }, [button, onClose]);
  return layer === null
    ? null
    : createPortal(
        <div
          ref={(element) => {
            box.current = element;
            return growth(element);
          }}
          id={id}
          role="status"
          data-name="help-words"
          style={at === null ? { visibility: "hidden" } : at}
          className="pointer-events-auto absolute z-50 flex w-72 max-w-[calc(100%-1.5rem)] flex-col gap-2 surface-float p-3 text-sm"
        >
          {children}
        </div>,
        layer,
      );
}
