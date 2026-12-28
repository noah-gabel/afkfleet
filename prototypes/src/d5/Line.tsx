// One line of the chat, the same in all three options: when, who, and what it says, plain and whole. The
// look around it is its class's; the text never changes with it.
import { MessageCircleIcon, UserRoundSearchIcon } from "lucide-react";
import { memo, type ReactNode } from "react";
import { useTip } from "../frame/window";
import { cx } from "../shared/ui";
import type { Read } from "../shared/world/chatRules";
import { type Allowed, groundOf, inColour, LineBadge, type LineLook, lookOf, Mark } from "./looks";

export const UNCHECKED = "Read out of the line's text. Minecraft doesn't check this name.";

/** The mark of a name that only the line's text says. */
function Unchecked() {
  const tip = useTip();
  return (
    <span
      data-name="unchecked-name"
      {...tip(UNCHECKED, "top")}
      className="inline-flex align-middle"
    >
      <UserRoundSearchIcon aria-hidden className="mx-0.5 size-3.5 text-console-muted" />
      <span className="sr-only"> ({UNCHECKED})</span>
    </span>
  );
}

/** Who a line is from, before what it says. A name that only the text says is marked, and stays in the text. */
function Sender({ read, bot }: { read: Read; bot: string }) {
  if (read.origin === "bot") {
    return (
      <span className="font-semibold">
        {read.by === null ? `${bot}:` : `${read.by} asked ${bot} to send:`}
      </span>
    );
  }
  if (read.sender === null) {
    return <span className="text-console-muted italic">Server</span>;
  }
  const { name, checked } = read.sender;
  return checked ? (
    <span className="font-semibold">
      {name}
      {read.kind === "whisper" ? " (whisper):" : ":"}
    </span>
  ) : (
    <Unchecked />
  );
}

/** What a line says, letter for letter. A name the app read in it is only heavier. */
function Text({ read: { text, sender } }: { read: Read }) {
  const at = sender === null || sender.checked ? -1 : text.indexOf(sender.name);
  return (
    <span data-name="line-text">
      {sender === null || at < 0 ? (
        text
      ) : (
        <>
          {text.slice(0, at)}
          <span className="font-semibold">{sender.name}</span>
          {text.slice(at + sender.name.length)}
        </>
      )}
    </span>
  );
}

/** What stands in a line: its time, its mark, who and what, and its badge. */
export const LineParts = memo(function LineParts({
  read,
  look,
  bot,
  children,
}: {
  read: Read;
  look: LineLook;
  bot: string;
  /** What an option has behind it. */
  children?: ReactNode;
}) {
  return (
    <>
      <span className="shrink-0 text-console-muted">{read.time}</span>
      <span className="flex w-3.5 shrink-0 justify-center pt-[3px]">
        <Mark icon={look.icon} />
      </span>
      <span
        className={cx(
          "min-w-0 flex-1 break-words",
          look.weight === "quiet" ? "text-console-muted" : "text-console-fg",
        )}
      >
        <Sender read={read} bot={bot} /> <Text read={read} />
      </span>
      {read.toBot === null || look.colour === "accent" ? null : (
        // It has a class of the server's, and names the bot as well.
        <span data-name="names-bot" className="inline-flex shrink-0 pt-[3px]">
          <MessageCircleIcon aria-hidden className="size-3.5 text-primary" />
          <span className="sr-only">It names the bot</span>
        </span>
      )}
      <LineBadge look={look} />
      {children}
    </>
  );
});

/** What a script and a screen reader can tell a line by. */
export const lineData = (read: Read) => ({
  "data-name": "chat-line",
  "data-row": read.id,
  "data-origin": read.origin,
  "data-class": read.gives?.id ?? "",
  "data-class-origin": read.gives?.origin ?? "",
  "data-to-bot": read.toBot ?? undefined,
});

/** The box of a line: its ground, and the coloured edge where it has a look. */
export const lineBox = (look: LineLook): string =>
  cx(
    // `relative`: what's only for a screen reader belongs to the line, not to whatever scrolls around it.
    "relative flex items-start gap-[0.75ch] rounded-sm border-l-3 py-px pr-1 pl-1.5",
    look.colour !== null || look.icon !== null ? "border-(--line)" : "border-transparent",
    groundOf(look.weight),
  );

/** A line in the stream that nothing can be done with. */
export const LineRow = memo(function LineRow({
  read,
  bot,
  palette,
  highlight,
}: { read: Read; bot: string } & Allowed) {
  const look = lookOf(read, { palette, highlight });
  return (
    <li {...lineData(read)} style={inColour(look.colour)} className={lineBox(look)}>
      <LineParts read={read} look={look} bot={bot} />
    </li>
  );
});

/** A line by itself, as the chat would show it: where a class is made, or a line is tried. */
export function OneLine({ read, look, bot }: { read: Read; look: LineLook; bot: string }) {
  return (
    <div
      data-name="one-line"
      data-class={read.gives?.id ?? ""}
      data-origin={read.origin}
      style={inColour(look.colour)}
      className="rounded-md bg-console-bg p-1.5 font-mono text-xs leading-5"
    >
      <div className={lineBox(look)}>
        <LineParts read={read} look={look} bot={bot} />
      </div>
    </div>
  );
}
