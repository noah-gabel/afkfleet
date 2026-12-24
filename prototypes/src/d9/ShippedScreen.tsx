// A preset that comes with afkfleet, on a screen of its own. Everyone reads what it brings and every value;
// it's never edited itself. An admin can correct what bots read on the server, for the whole fleet, and a
// correction says who made it and has a way back (D9-1). A command can't be corrected: for that there's a
// copy of one's own.
import { CopyIcon, LockIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { whenOf } from "../d3/a/Fault";
import { Field, INPUT } from "../d3/shared/fields";
import { useAppWindow } from "../frame/window";
import { plural } from "../shared/format";
import { arrive } from "../shared/motion/acts";
import { Moves } from "../shared/motion/Moves";
import { useComing } from "../shared/motion/useComing";
import { useShell } from "../shared/shell";
import { Button, cx, Panel, ScreenHead } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import {
  BLANKS,
  type DetailKey,
  detailOf,
  inWords,
  isCorrectable,
  type Shipped,
  withCorrections,
  wrongIn,
} from "../shared/world/presets";
import { asTitle } from "../shared/world/servers";
import type { ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Confirm } from "./Confirm";
import { Differences } from "./Differences";
import { SeenInstead } from "./SeenInstead";
import { copyScreen } from "./screens";
import { Pattern, Value } from "./Value";
import { Values } from "./Values";
import { VersionCheck } from "./VersionCheck";
import { WhoUses } from "./WhoUses";
import { broughtBy, presetsOf, together, versionWords } from "./words";

export function ShippedScreen({ server, focus }: { server: ServerId; focus: DetailKey | null }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const { name } = serverOf(server);
  const shipped = presetsOf(world).shipped[server];
  const admin = world.persona === "admin";
  if (shipped === undefined) {
    return <ScreenHead title={`${name} has no preset`} />;
  }
  return (
    <div data-name="shipped-preset">
      <Moves className="flex flex-col gap-cards">
        <ScreenHead title={`${name} preset`}>
          <Button
            data-name="make-a-copy"
            variant="outline"
            onClick={() => openServer?.(copyScreen(server))}
          >
            <CopyIcon aria-hidden />
            Make my own copy
          </Button>
        </ScreenHead>
        <div data-key="about" className="flex flex-col gap-1">
          <p>
            Brings {together(broughtBy(shipped.details))}. It applies by itself to every bot on{" "}
            {name}.
          </p>
          <p className="flex flex-wrap gap-x-3 text-note text-muted-foreground">
            <span data-name="preset-version">
              {versionWords(shipped)}. A new one comes with afkfleet.
            </span>
            <VersionCheck server={server} />
          </p>
        </div>
        {admin && shipped.asks.length > 0 ? <Asks server={server} shipped={shipped} /> : null}
        <p data-key="never-edited" data-name="never-edited" className="text-muted-foreground">
          {admin
            ? "The shipped preset is never edited itself. What your bots read on the server you can correct for the whole fleet; every correction stands beside the shipped value."
            : "The shipped preset is never edited itself. An admin can correct what bots read on the server. To change anything else, make your own copy."}
        </p>
        <Values
          details={withCorrections(shipped)}
          extra={(key) => (
            <Extra server={server} shipped={shipped} of={key} focused={key === focus} />
          )}
          foot={(group) =>
            admin && group !== "sidebar" && group !== "elsewhere" ? (
              <p
                data-name="command-stays"
                className="mt-2 flex items-start gap-1.5 text-note text-muted-foreground"
              >
                <LockIcon aria-hidden className="mt-0.5 size-3.5 shrink-0" />A command can't be
                corrected here. Make your own copy to change one.
              </p>
            ) : null
          }
        />
        <WhoUses server={server} preset={null} />
      </Moves>
    </div>
  );
}

/** Beside a value: who corrected it and the shipped one, and for an admin what they can do about it. */
function Extra({
  server,
  shipped,
  of,
  focused,
}: {
  server: ServerId;
  shipped: Shipped;
  of: DetailKey;
  focused: boolean;
}) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const admin = world.persona === "admin";
  const { name } = serverOf(server);
  const correction = shipped.corrections[of];
  const now = correction?.text ?? shipped.details[of];
  const { picks } = presetsOf(world);
  const [open, setOpen] = useState<"correct" | "back" | null>(null);
  /** What the bot saw there, once it's taken into the field. */
  const [taken, setTaken] = useState<string | null>(null);
  const place = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (focused) {
      place.current?.parentElement?.scrollIntoView({ block: "center" });
    }
  }, [focused]);
  const close = () => {
    setOpen(null);
    setTaken(null);
  };
  return (
    <>
      <span ref={place} className="contents">
        {admin && isCorrectable(of) ? (
          <Button
            data-name="correct"
            variant="outline"
            size="sm"
            aria-label={`Correct ${inWords(of)}`}
            aria-expanded={open === "correct"}
            onClick={() => (open === "correct" ? close() : setOpen("correct"))}
          >
            Correct
          </Button>
        ) : null}
      </span>
      {correction === undefined ? null : (
        <CorrectedNote
          of={of}
          text={`Corrected by ${correction.who}, ${whenOf(correction.at)}.`}
          shipped={shipped.details[of]}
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
        </CorrectedNote>
      )}
      {open === "back" ? (
        <Confirm
          name="back-asks"
          yes="Back to the shipped value"
          onNo={close}
          onYes={() => {
            close();
            act({ type: "take-back-correction", server, key: of });
            note(`${asTitle(of)} is as it ships again.`);
          }}
        >
          Every bot on this preset reads <Value of={of} value={shipped.details[of]} /> again, from
          its next turn on.
        </Confirm>
      ) : null}
      {admin && open !== "correct" ? (
        <div className="w-full empty:hidden">
          <SeenInstead
            of={of}
            value={now}
            isOf={(bot) => bot.server === server && picks[bot.name] === undefined}
            onUse={(sees) => {
              setTaken(sees);
              setOpen("correct");
            }}
          />
        </div>
      ) : null}
      {open === "correct" ? (
        <CorrectForm
          key={taken}
          of={of}
          now={now}
          taken={taken}
          onCancel={close}
          onSave={(text) => {
            close();
            act({ type: "correct", server, key: of, text });
            note(`${asTitle(of)} is corrected for every bot on the ${name} preset.`);
          }}
        />
      ) : null}
    </>
  );
}

/** Who corrected the value and when, and what ships. */
function CorrectedNote({
  of,
  text,
  shipped,
  children,
}: {
  of: DetailKey;
  text: string;
  shipped: string;
  children: React.ReactNode;
}) {
  const coming = useComing<HTMLDivElement>();
  return (
    <div
      ref={coming}
      data-name="corrected"
      className="relative flex w-full flex-wrap items-baseline gap-x-3 text-note text-muted-foreground"
    >
      <span>
        {text} Shipped: <Value of={of} value={shipped} />
      </span>
      {children}
    </div>
  );
}

/** The one value, typed or taken from what a bot saw. What saving means stands over the button. */
function CorrectForm({
  of,
  now,
  taken,
  onSave,
  onCancel,
}: {
  of: DetailKey;
  now: string;
  taken: string | null;
  onSave: (text: string) => void;
  onCancel: () => void;
}) {
  const [text, setText] = useState(taken ?? now);
  const coming = useComing<HTMLFormElement>();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const input = box.current?.querySelector("input");
    if (input != null) {
      input.focus({ preventScroll: true });
      input.scrollIntoView({ block: "nearest" });
      if (taken !== null) {
        arrive(input, { what: "word" });
      }
    }
  }, [taken]);
  const typed = text.trim();
  const wrong = typed === "" ? "It can't be empty." : wrongIn(of, typed);
  const isStopped = wrong !== null || typed === now;
  const save = () => {
    if (!isStopped) {
      onSave(typed);
    }
  };
  return (
    <form
      ref={coming}
      data-name="correct-form"
      className="relative flex w-full flex-col gap-2 surface-quiet p-3"
      onSubmit={(event) => {
        event.preventDefault();
        save();
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          onCancel();
        }
      }}
    >
      <div ref={box}>
        <Field
          name="correct-field"
          label={detailOf(of).label}
          problem={wrong}
          hint={
            BLANKS[of] === undefined ? null : (
              <>
                It reads: <Pattern of={of} value={typed} />
              </>
            )
          }
        >
          {({ id, describedBy, invalid }) => (
            <input
              id={id}
              aria-describedby={describedBy}
              aria-invalid={invalid}
              type="text"
              spellCheck={false}
              autoComplete="off"
              value={text}
              onChange={(event) => setText(event.target.value)}
              className={cx(INPUT, "w-full")}
            />
          )}
        </Field>
      </div>
      <p data-name="correct-means">
        Every bot on this preset reads this instead, from its next turn on. The audit log keeps the
        old text and the new one.
      </p>
      <div className="flex flex-wrap gap-2">
        <Button data-name="correct-save" size="sm" disabled={isStopped} onClick={save}>
          Correct it for everyone
        </Button>
        <Button data-name="correct-cancel" variant="outline" size="sm" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}

/** A new version says something else about a value that was corrected: one answer for each. */
function Asks({ server, shipped }: { server: ServerId; shipped: Shipped }) {
  const { act } = useWorld();
  return (
    <Panel
      name="preset-asks"
      title={`Version ${shipped.version} has its own value for ${plural(shipped.asks.length, "correction")}`}
    >
      <p className="mb-1 text-muted-foreground">
        Every bot on this preset goes on with the corrected value until you decide, and by what you
        pick from its next turn on.
      </p>
      <Moves as="ul" className="-mb-1 rule-y">
        {shipped.asks.map((key) => (
          <li key={key} data-name="preset-ask" className="flex flex-col gap-2 py-2.5">
            <Differences
              of={key}
              one={{
                label: `Corrected by ${shipped.corrections[key]?.who ?? "an admin"}`,
                value: shipped.corrections[key]?.text ?? "",
              }}
              other={{ label: `Version ${shipped.version}`, value: shipped.details[key] }}
            />
            <div className="flex flex-wrap gap-2">
              <Button
                data-name="keep-correction"
                variant="outline"
                size="sm"
                aria-label={`Keep the corrected value: ${inWords(key)}`}
                onClick={() => act({ type: "decide", server, key, takes: false })}
              >
                Keep the corrected value
              </Button>
              <Button
                data-name="take-shipped"
                variant="outline"
                size="sm"
                aria-label={`Take version ${shipped.version}'s: ${inWords(key)}`}
                onClick={() => act({ type: "decide", server, key, takes: true })}
              >
                Take version {shipped.version}'s
              </Button>
            </div>
          </li>
        ))}
      </Moves>
    </Panel>
  );
}
