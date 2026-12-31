// The picture through the bot's eyes with all that a person moves it by: the whole of option A, and what's one
// press away in B and C.
import { EyeIcon } from "lucide-react";
import type { ReactNode } from "react";
import type { Bot } from "../shared/world/types";
import type { Hand } from "./hand";
import type { Look } from "./looks";
import { Grip, Shown } from "./Shown";
import { OnView } from "./Stage";
import type { Stream } from "./stream";

export function EyesPicture({
  bot,
  stream,
  hand,
  says = true,
}: {
  bot: Bot;
  stream: Stream;
  hand: Hand<Look>;
  /** Why there's none is said here. */
  says?: boolean;
}) {
  return (
    <>
      <Shown kind="eyes" bot={bot} stream={stream} at={hand.at} says={says} />
      {stream.isUndrawable ? null : (
        <Grip
          hand={hand}
          stream={stream}
          label={`What ${bot.name} sees`}
          keys="The arrows look around, Home looks ahead again."
        />
      )}
    </>
  );
}

/** Back to where the bot looks itself. */
export function LookAhead({ hand }: { hand: Hand<Look> }) {
  return (
    <OnView
      data-name="view-back"
      aria-disabled={!hand.isMoved}
      className="justify-self-start"
      onClick={hand.back}
    >
      <EyeIcon aria-hidden />
      Look ahead again
    </OnView>
  );
}

/** Between an option's own picture and what the bot sees. */
export function EyesSwitch({
  isEyes,
  own,
  icon,
  onSwitch,
}: {
  isEyes: boolean;
  /** What the option's own picture is called: `From outside`, `The map`. */
  own: string;
  icon: ReactNode;
  onSwitch: () => void;
}) {
  return (
    <OnView data-name={isEyes ? "its-own" : "its-eyes"} onClick={onSwitch}>
      {isEyes ? icon : <EyeIcon aria-hidden />}
      {isEyes ? own : "Its eyes"}
    </OnView>
  );
}
