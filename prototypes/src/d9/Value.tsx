// One value of a preset, as everybody can read it: a command as it's typed, a sentence of the server with
// what's different each time as a blank, several texts one under the other.
import { Fragment } from "react";
import { answersIn, type DetailKey, detailOf, partsOf, shownValue } from "../shared/world/presets";

export function Value({ of, value }: { of: DetailKey; value: string }) {
  if (value === "") {
    return <span className="text-muted-foreground">Not filled in</span>;
  }
  switch (detailOf(of).kind) {
    case "command":
      return <span className="font-mono">{value}</span>;
    case "pattern":
      return <Pattern of={of} value={value} />;
    case "patterns":
      return answersIn(value).length === 1 ? (
        <Pattern of={of} value={value} />
      ) : (
        <span className="flex flex-col gap-1">
          {answersIn(value).map((line) => (
            <Pattern key={line} of={of} value={line} />
          ))}
        </span>
      );
    case "texts":
      return (
        <span className="flex flex-col">
          {value.split("\n").map((text) => (
            <span key={text}>“{text}”</span>
          ))}
        </span>
      );
    case "reading":
      return <span>{shownValue(of, value)}</span>;
    default:
      return <span>“{value}”</span>;
  }
}

/** The server's sentence with its blanks: nobody has to read curly brackets. */
export function Pattern({ of, value }: { of: DetailKey; value: string }) {
  let at = 0;
  return (
    <span>
      {partsOf(of, value).map((part) => {
        at += 1;
        return typeof part === "string" ? (
          <Fragment key={at}>{part}</Fragment>
        ) : (
          <span
            key={at}
            data-name="blank"
            className="rounded-md bg-muted px-1.5 py-0.5 text-note text-muted-foreground"
          >
            {part.label}
          </span>
        );
      })}
    </span>
  );
}
