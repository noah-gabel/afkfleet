// The "?" beside a title or a setting: what would be a paragraph in the way opens from it
// (docs/design/decisions.md, T-13). It stands beside a heading, never in it.
import { CircleHelpIcon } from "lucide-react";
import { type ReactNode, useId, useRef, useState } from "react";

import { Button } from "./Button";
import { Float } from "./Float";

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
  const id = useId();
  return (
    <>
      <Button
        ref={button}
        variant="ghost"
        size="icon-sm"
        aria-label={`About: ${about}`}
        aria-expanded={isOpen}
        aria-controls={isOpen ? id : undefined}
        onClick={() => setOpen(!isOpen)}
        className="text-muted-foreground"
      >
        <CircleHelpIcon aria-hidden />
      </Button>
      {/* There before its words are: a screen reader says what comes into it. */}
      <div role="status" className="contents">
        {isOpen ? (
          <Float
            id={id}
            control={button}
            onClose={() => setOpen(false)}
            align="middle"
            className="flex w-72 max-w-[calc(100vw-1.5rem)] flex-col gap-2 p-3"
          >
            {children}
          </Float>
        ) : null}
      </div>
    </>
  );
}
