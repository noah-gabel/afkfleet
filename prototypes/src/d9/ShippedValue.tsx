// Beside a value of a shipped preset: who corrected it and the shipped one, or which command is suggested in
// its place and who types that already; and for an admin what they can do about it.
import { type ReactNode, useState } from "react";
import { whenOf } from "../d3/a/Fault";
import { useComing } from "../shared/motion/useComing";
import { Button } from "../shared/ui";
import { knownTo } from "../shared/world/known";
import {
  answersIn,
  type Correction,
  type DetailKey,
  detailOf,
  inWords,
  isCorrectable,
  type Shipped,
  withAnswer,
} from "../shared/world/presets";
import { leftCommands } from "../shared/world/suggest";
import type { ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Confirm } from "./Confirm";
import { SeenInstead } from "./SeenInstead";
import { SuggestedReplies } from "./SuggestedReplies";
import { Value } from "./Value";
import { ValueForm } from "./ValueForm";
import { goByShipped, presetsOf, together } from "./words";

export function ShippedValue({
  server,
  shipped,
  of,
}: {
  server: ServerId;
  shipped: Shipped;
  of: DetailKey;
}) {
  const { world, act } = useWorld();
  const admin = world.persona === "admin";
  const correction = shipped.corrections[of];
  const suggestion = shipped.suggested[of];
  const ships = shipped.details[of];
  const now = correction?.text ?? ships;
  /** Answers beside the shipped one, not another in its place. */
  const isAdded = of === "paid" && answersIn(now).includes(ships);
  const { picks } = presetsOf(world);
  const [open, setOpen] = useState<"correct" | "suggest" | "back" | null>(null);
  /** What the bot saw there, once it's taken into the field. */
  const [taken, setTaken] = useState<string | null>(null);
  const close = () => {
    setOpen(null);
    setTaken(null);
  };
  const toggle = (what: "correct" | "suggest") => () => (open === what ? close() : setOpen(what));
  return (
    <>
      {admin && isCorrectable(of) ? (
        <Button
          data-name="correct"
          variant="outline"
          size="sm"
          aria-label={`Correct ${inWords(of)}`}
          aria-expanded={open === "correct"}
          onClick={toggle("correct")}
        >
          Correct
        </Button>
      ) : admin && detailOf(of).kind === "command" && ships !== "" ? (
        <Button
          data-name="suggest-another"
          variant="outline"
          size="sm"
          aria-label={`Suggest another command for ${ships}`}
          aria-expanded={open === "suggest"}
          onClick={toggle("suggest")}
        >
          Suggest another command
        </Button>
      ) : null}
      {correction === undefined ? null : (
        <Beside
          name="corrected"
          text={
            <>
              {isAdded ? "Answer added" : "Corrected"} by {correction.who}, {whenOf(correction.at)}.
              Shipped: <Value of={of} value={ships} />
            </>
          }
        >
          {admin && open !== "back" ? (
            <Button
              data-name="back-to-shipped"
              variant="link"
              size="sm"
              className="h-auto px-0!"
              aria-label={`Back to the shipped value: ${inWords(of)}`}
              onClick={() => setOpen("back")}
            >
              Back to the shipped value
            </Button>
          ) : null}
        </Beside>
      )}
      {suggestion === undefined ? null : (
        <SuggestedCommand server={server} of={of} suggestion={suggestion} />
      )}
      <StillTyped server={server} of={of} ships={ships} />
      {open === "back" ? (
        <Confirm
          name="back-asks"
          yes="Back to the shipped value"
          onNo={close}
          onYes={() => {
            close();
            act({ type: "take-back-correction", server, key: of });
          }}
        >
          {isAdded ? "The added answers are gone then: every" : "Every"} bot on this preset{" "}
          {isAdded ? "knows only" : "reads"} <Value of={of} value={ships} /> again, from its next
          turn on.
        </Confirm>
      ) : null}
      {admin && open !== "correct" ? (
        <div className="flex w-full flex-col gap-2 empty:hidden">
          {of === "paid" ? <SuggestedReplies preset={{ server }} /> : null}
          <SeenInstead
            of={of}
            value={now}
            isOf={(bot) => bot.server === server && picks[bot.name] === undefined}
            onUse={(sees) => {
              setTaken(of === "paid" ? withAnswer(now, sees) : sees);
              setOpen("correct");
            }}
          />
        </div>
      ) : null}
      {open === "correct" ? (
        <ValueForm
          key={taken}
          name="correct"
          of={of}
          start={now}
          taken={taken}
          label={detailOf(of).label}
          refuses={(text) => (text === "" ? "It can't be empty." : text === now ? "" : null)}
          means="Every bot on this preset reads this instead, from its next turn on. The audit log keeps the old text and the new one."
          yes="Correct it for everyone"
          onCancel={close}
          onSave={(text) => {
            close();
            act({ type: "correct", server, key: of, text });
          }}
        />
      ) : null}
      {open === "suggest" ? (
        <ValueForm
          name="suggest"
          of={of}
          start=""
          label={`In place of ${ships}`}
          refuses={(text) =>
            text === ""
              ? ""
              : text === ships
                ? "That's the one that ships."
                : text === suggestion?.text
                  ? "That's suggested already."
                  : null
          }
          means={`This changes no bot. Each bot on this preset keeps ${ships} until someone with Manage on it accepts yours. The audit log keeps both.`}
          yes="Suggest it"
          onCancel={close}
          onSave={(text) => {
            close();
            act({ type: "suggest-command", server, key: of, text });
          }}
        />
      ) : null}
    </>
  );
}

/** What stands under a value because an admin did something. */
function Beside({ name, text, children }: { name: string; text: ReactNode; children?: ReactNode }) {
  const coming = useComing<HTMLDivElement>();
  return (
    <div
      ref={coming}
      data-name={name}
      className="relative flex w-full flex-wrap items-baseline gap-x-3 text-note text-muted-foreground"
    >
      <span>{text}</span>
      {children}
    </div>
  );
}

/** The command an admin suggests, and which of the bots here type it by now. */
function SuggestedCommand({
  server,
  of,
  suggestion: { text, who, at },
}: {
  server: ServerId;
  of: DetailKey;
  suggestion: Correction;
}) {
  const { world, act } = useWorld();
  const [asks, setAsks] = useState(false);
  const admin = world.persona === "admin";
  const bots = goByShipped(world, server);
  const took = bots.filter((bot) => knownTo(world, bot)[of] === text).map(({ name }) => name);
  const others = bots.map(({ name }) => name).filter((name) => !took.includes(name));
  const waits =
    others.length === 0
      ? ""
      : ` ${together(others)} ${others.length === 1 ? "waits" : "wait"} until someone with Manage accepts it on the bot's page.`;
  return (
    <>
      <Beside
        name="suggested-note"
        text={
          <>
            Suggested by {who}, {whenOf(at)}: <Value of={of} value={text} />.{" "}
            {took.length === 0
              ? "None of the bots you can see types it yet."
              : `${together(took)} ${took.length === 1 ? "types" : "type"} it.`}
            {waits}
          </>
        }
      >
        {admin && !asks ? (
          <Button
            data-name="take-back-suggestion"
            variant="link"
            size="sm"
            className="h-auto px-0!"
            aria-label={`Take the suggestion ${text} back`}
            onClick={() => setAsks(true)}
          >
            Take it back
          </Button>
        ) : null}
      </Beside>
      {asks ? (
        <Confirm
          name="take-back-asks"
          yes="Take it back"
          onNo={() => setAsks(false)}
          onYes={() => act({ type: "take-back-suggestion", server, key: of })}
        >
          Nobody is offered {text} any more. A bot that types it already keeps it, until someone
          with Manage on it goes back.
          {took.length === 0 ? "" : ` Of those you can see: ${together(took)}.`}
        </Confirm>
      ) : null}
    </>
  );
}

/** The bots that go on typing a command whose suggestion was taken back. */
function StillTyped({ server, of, ships }: { server: ServerId; of: DetailKey; ships: string }) {
  const { world } = useWorld();
  const left = goByShipped(world, server).flatMap((bot) =>
    leftCommands(world, bot)
      .filter((one) => one.key === of)
      .map(({ text }) => ({ text, name: bot.name })),
  );
  return [...new Set(left.map(({ text }) => text))].map((text) => {
    const names = left.filter((one) => one.text === text).map(({ name }) => name);
    return (
      <Beside
        key={text}
        name="still-typed"
        text={
          <>
            {together(names)} still {names.length === 1 ? "types" : "type"}{" "}
            <Value of={of} value={text} />, which isn't suggested any more. Someone with Manage can
            go back to {ships} on the bot's page.
          </>
        }
      />
    );
  });
}
