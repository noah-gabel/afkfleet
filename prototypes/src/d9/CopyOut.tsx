// A button that copies a text out of the app, and says what it copied; where a browser won't copy, the
// text stands there to be marked by hand.
import { CheckIcon, CopyIcon } from "lucide-react";
import { useState } from "react";
import { copyText } from "../frame/copy";
import { Button } from "../shared/ui";

export function CopyOut({
  name,
  label,
  text,
  shown = false,
}: {
  name: string;
  label: string;
  text: string;
  /** The text is on the screen anyway, so it isn't repeated. */
  shown?: boolean;
}) {
  const [copied, setCopied] = useState<boolean | null>(null);
  return (
    <>
      <Button
        data-name={name}
        variant="outline"
        size="sm"
        onClick={() => void copyText(text).then(setCopied)}
      >
        {copied === true ? <CheckIcon aria-hidden /> : <CopyIcon aria-hidden />}
        {label}
      </Button>
      <output className="order-last basis-full text-note text-muted-foreground empty:hidden">
        {copied === null ? null : (
          <>
            {copied ? "Copied" : "It couldn't be copied. Mark it by hand"}
            {shown ? "." : ": "}
            {shown ? null : (
              <span data-name="copied-text" className="font-mono select-text">
                {text}
              </span>
            )}
          </>
        )}
      </output>
    </>
  );
}
