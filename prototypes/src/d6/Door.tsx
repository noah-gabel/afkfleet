// The door (D6): the three steps nobody can skip, one quiet page each. Connect takes the admin's whole
// message and picks the address and the code out of it, and nothing is sent before the person has seen both.
// What's typed stands in the fake world, so the prototype's bar can fill it in.
import { FileIcon } from "lucide-react";
import { type FormEvent, useEffect, useRef, useState } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { NOT_HERE, useAppWindow } from "../frame/window";
import { StepHead } from "../shared/StepHead";
import { Button, cx } from "../shared/ui";
import {
  type Door as DoorState,
  foundIn,
  isRefused,
  isSilent,
  type SetupAction,
} from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { DOOR_STOPS, GUIDE_STOPS, PageFrame } from "./Page";
import { Tick } from "./Tick";
import { RecoveryCodes, SixBoxes } from "./TwoFactor";

/** How long the fake server takes to answer, and until nobody waits for one that doesn't, in ms. */
const ANSWERS = 900;
const GIVES_UP = 3_500;

type Change = (change: Partial<DoorState>) => void;

/** The door's page. `hasRail`: option A, whose guide goes on after it. */
export function Door({ hasRail }: { hasRail: boolean }) {
  const { world, act } = useWorld();
  const door = world.setup?.door;
  if (door === undefined) {
    return null;
  }
  const send = (step: SetupAction) => act({ type: "setup", step });
  const change: Change = (is) => send({ do: "door", change: is });
  const frame = {
    hasRail,
    stops: hasRail ? GUIDE_STOPS : DOOR_STOPS,
    at: door.step === "codes" ? "2fa" : door.step,
    page: door.step,
  };
  switch (door.step) {
    case "connect":
      return <Connect frame={frame} door={door} change={change} />;
    case "sign-in":
      return <SignIn frame={frame} door={door} change={change} />;
    case "2fa":
      return (
        <PageFrame {...frame} name="door-2fa" title="2FA">
          <SixBoxes
            typed={door.code}
            onType={(code) => change({ code })}
            onRight={() => change({ step: "codes" })}
          />
        </PageFrame>
      );
    case "codes":
      return (
        <PageFrame {...frame} name="door-codes" title="2FA">
          <RecoveryCodes
            next={hasRail ? "Go on with your first bot" : "Open afkfleet"}
            onDone={() => send({ do: "enter" })}
          />
        </PageFrame>
      );
  }
}

type Frame = Pick<Parameters<typeof PageFrame>[0], "hasRail" | "stops" | "at" | "page">;

/** One field for the whole message. */
function Connect({ frame, door, change }: { frame: Frame; door: DoorState; change: Change }) {
  const { act } = useWorld();
  const { note } = useAppWindow();
  const { address, code } = foundIn(door.text);
  const [phase, setPhase] = useState<"idle" | "busy" | "silent">("idle");
  const [certificate, setCertificate] = useState<"none" | "asked" | "chosen" | "compared">("none");
  useEffect(() => {
    if (phase !== "busy" || address === null) {
      return;
    }
    const silent = isSilent(address);
    const timer = window.setTimeout(
      () =>
        silent
          ? setPhase("silent")
          : act({ type: "setup", step: { do: "door", change: { step: "sign-in" } } }),
      silent ? GIVES_UP : ANSWERS,
    );
    return () => window.clearTimeout(timer);
  }, [phase, address, act]);
  const isEmpty = door.text.trim() === "";
  const isReady = address !== null && code !== null && certificate !== "chosen";
  const connect = (event?: FormEvent) => {
    event?.preventDefault();
    if (isReady && phase !== "busy") {
      setPhase("busy");
    }
  };
  return (
    <PageFrame
      {...frame}
      name="door-connect"
      title="Connect"
      footer={
        phase === "busy" ? (
          <>
            <Button
              key="cancel"
              data-name="cancel-waiting"
              variant="outline"
              size="lg"
              onClick={() => setPhase("idle")}
            >
              Cancel
            </Button>
            <p role="status" className="flex flex-1 items-center text-muted-foreground">
              Connecting to {address?.replace("https://", "")}…
            </p>
          </>
        ) : (
          <Button
            key="connect"
            data-name="connect"
            size="lg"
            className="flex-1"
            disabled={!isReady}
            onClick={() => connect()}
          >
            {isEmpty
              ? "Paste the invitation first"
              : code === null || address === null
                ? "Paste the whole message"
                : certificate === "chosen"
                  ? "Compare the fingerprint first"
                  : phase === "silent"
                    ? "Try again"
                    : "Connect"}
          </Button>
        )
      }
    >
      <Field
        name="invitation-field"
        label="Paste the whole message your admin sent you"
        problem={
          isEmpty || address !== null
            ? null
            : "There's no server address in it. It begins with https://."
        }
      >
        {({ id, describedBy, invalid }) => (
          <textarea
            id={id}
            rows={4}
            spellCheck={false}
            autoComplete="off"
            aria-describedby={describedBy}
            aria-invalid={invalid}
            readOnly={phase === "busy"}
            value={door.text}
            onChange={(event) => {
              setPhase("idle");
              change({ text: event.target.value });
            }}
            className={cx(INPUT, "h-auto w-full resize-none py-2 text-note")}
          />
        )}
      </Field>
      <Found
        address={address}
        code={code}
        isSilent={phase === "silent"}
        onSignIn={() => note(`Signing in with an existing name: ${NOT_HERE.toLowerCase()}`)}
      />
      <p data-name="only-known-fleets">
        Only connect to a fleet run by someone you know. It will keep a sign-in for your bot's
        Minecraft account.
      </p>
      <Certificate is={certificate} onChange={setCertificate} />
    </PageFrame>
  );
}

/** What was found in the message, before anything is sent; and in its place, that nobody answers there. */
function Found({
  address,
  code,
  isSilent,
  onSignIn,
}: {
  address: string | null;
  code: string | null;
  isSilent: boolean;
  onSignIn: () => void;
}) {
  const host = address?.replace("https://", "");
  return (
    <div
      data-name={isSilent ? "no-answer" : "found-in-invitation"}
      aria-live="polite"
      className={cx(
        "flex min-h-24 flex-col gap-0.5",
        isSilent ? "surface-alert" : "justify-center surface-quiet px-3 py-2",
      )}
    >
      {host === undefined ? (
        <p className="mx-auto max-w-xs text-center text-muted-foreground">
          afkfleet finds the server and the code in it, and shows them here before anything is sent.
        </p>
      ) : (
        <>
          <p className={isSilent ? "font-semibold" : "text-note text-muted-foreground"}>
            {isSilent ? "Nobody answers at" : "You connect to"}
          </p>
          <p data-name="fleet-address" className="font-mono type-title break-all">
            {host}
          </p>
          {isSilent ? (
            <p>
              If your internet works, the server is off, or the address is old. Ask who invited you.
            </p>
          ) : code === null ? (
            <p className="flex flex-wrap items-center gap-x-3">
              The invite code is missing.
              <Button
                data-name="has-sign-in"
                variant="link"
                size="sm"
                className="px-0!"
                onClick={onSignIn}
              >
                I already have a sign-in
              </Button>
            </p>
          ) : (
            <p className="text-note text-muted-foreground">
              with the code{" "}
              <span data-name="invite-code" className="font-mono text-foreground">
                {code}
              </span>
            </p>
          )}
        </>
      )}
    </div>
  );
}

const FINGERPRINT = "DE:M0:12:34:56:78:9A:BC:DE:F0:12:34:56:78:9A:BC";

/** Today's way for a server with a certificate of its own, behind one line. */
function Certificate({
  is,
  onChange,
}: {
  is: "none" | "asked" | "chosen" | "compared";
  onChange: (is: "none" | "asked" | "chosen" | "compared") => void;
}) {
  const isOpen = is !== "none";
  return (
    <div data-name="certificate" className="flex flex-col items-start gap-2">
      <Button
        data-name="has-certificate"
        variant="link"
        size="sm"
        className="px-0!"
        aria-expanded={isOpen}
        onClick={() => onChange(isOpen ? "none" : "asked")}
      >
        My admin sent a certificate file
      </Button>
      {isOpen ? (
        <div className="flex w-full flex-col items-start gap-2 surface-quiet p-3">
          <p>Only choose a file your admin gave you. afkfleet then trusts this server by it.</p>
          <Button
            data-name="choose-certificate"
            variant="outline"
            size="sm"
            aria-label={is === "asked" ? undefined : "fleet-ca.crt: choose another file"}
            onClick={() => onChange(is === "asked" ? "chosen" : "asked")}
          >
            <FileIcon aria-hidden />
            {is === "asked" ? "Choose the file" : "fleet-ca.crt"}
          </Button>
          {is === "asked" ? null : (
            <>
              <p className="text-note">
                Its fingerprint:{" "}
                <span data-name="fingerprint" className="font-mono break-all select-text">
                  {FINGERPRINT}
                </span>
              </p>
              <Tick
                name="compared-fingerprint"
                on={is === "compared"}
                onChange={(on) => onChange(on ? "compared" : "chosen")}
              >
                My admin's fingerprint is the same
              </Tick>
            </>
          )}
        </div>
      ) : null}
    </div>
  );
}

const NAME = /^[a-z0-9][a-z0-9_.-]{2,31}$/i;
const SHORTEST = 12;

/** A name and a password. Whether the invite still counts is known only now, when it's used. */
function SignIn({ frame, door, change }: { frame: Frame; door: DoorState; change: Change }) {
  const { world, act } = useWorld();
  const { address, code } = foundIn(door.text);
  const [phase, setPhase] = useState<"idle" | "busy" | "refused">("idle");
  const [shown, setShown] = useState(false);
  const [tried, setTried] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  useEffect(() => {
    if (phase !== "busy") {
      return;
    }
    const timer = window.setTimeout(
      () =>
        code !== null && isRefused(code)
          ? setPhase("refused")
          : act({ type: "setup", step: { do: "door", change: { step: "2fa" } } }),
      ANSWERS,
    );
    return () => window.clearTimeout(timer);
  }, [phase, code, act]);
  const isTaken = world.people.some(
    (one) => one.name !== world.me && one.name === door.name.toLowerCase(),
  );
  const wrongName = !NAME.test(door.name)
    ? "3 to 32 letters, digits, or . _ and -, with a letter or a digit first."
    : isTaken
      ? "Somebody on this server has that name."
      : null;
  const wrongPassword = door.password.length < SHORTEST ? `At least ${SHORTEST} characters.` : null;
  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    setTried(true);
    if (wrongName !== null || wrongPassword !== null) {
      // To the field that's wrong, the first of them.
      form.current?.querySelectorAll("input")[wrongName === null ? 1 : 0]?.focus();
    } else if (phase !== "busy") {
      setPhase("busy");
    }
  };
  return (
    <PageFrame
      {...frame}
      name="door-sign-in"
      title="Your sign-in"
      footer={
        phase === "refused" ? (
          <Button
            key="again"
            data-name="another-invitation"
            size="lg"
            className="flex-1"
            onClick={() => change({ step: "connect", text: "" })}
          >
            Paste another invitation
          </Button>
        ) : (
          <>
            <Button
              variant="outline"
              size="lg"
              onClick={() => (phase === "busy" ? setPhase("idle") : change({ step: "connect" }))}
            >
              {phase === "busy" ? "Cancel" : "Back"}
            </Button>
            <Button
              key="make"
              data-name="make-sign-in"
              size="lg"
              className="flex-1"
              aria-disabled={phase === "busy"}
              onClick={() => submit()}
            >
              {phase === "busy" ? "Asking the server…" : "Make my sign-in"}
            </Button>
          </>
        )
      }
    >
      <StepHead
        title="Choose a name and a password"
        line={`They're for ${address?.replace("https://", "") ?? "this server"}, not for Minecraft or Microsoft.`}
      />
      <form ref={form} className="flex flex-col gap-3" onSubmit={submit}>
        <Field
          name="sign-in-name"
          label="Name"
          hint="Others on this server see it."
          problem={tried ? wrongName : null}
        >
          {({ id, describedBy, invalid }) => (
            <input
              id={id}
              type="text"
              autoComplete="off"
              spellCheck={false}
              aria-describedby={describedBy}
              aria-invalid={invalid}
              value={door.name}
              onChange={(event) => change({ name: event.target.value.trim() })}
              className={cx(INPUT, "w-full")}
            />
          )}
        </Field>
        <Field
          name="sign-in-password"
          label="Password"
          hint={`At least ${SHORTEST} characters. A few words in a row are easy to remember.`}
          problem={tried ? wrongPassword : null}
        >
          {({ id, describedBy, invalid }) => (
            <span className="flex gap-2">
              <input
                id={id}
                type={shown ? "text" : "password"}
                autoComplete="off"
                aria-describedby={describedBy}
                aria-invalid={invalid}
                value={door.password}
                onChange={(event) => change({ password: event.target.value })}
                className={cx(INPUT, "flex-1")}
              />
              <Button
                variant="outline"
                aria-label={shown ? "Hide the password" : "Show the password"}
                onClick={() => setShown(!shown)}
              >
                {shown ? "Hide" : "Show"}
              </Button>
            </span>
          )}
        </Field>
        <button type="submit" hidden aria-hidden tabIndex={-1} />
      </form>
      {phase === "refused" ? (
        <div data-name="invite-refused" role="alert" className="surface-alert">
          <p className="font-semibold">The server doesn't take your invite.</p>
          <p>It was used already, taken back, or is too old. Ask who invited you for a new one.</p>
        </div>
      ) : (
        <p data-name="invite-filled-in" className="text-note text-muted-foreground">
          Your invite <span className="font-mono text-foreground">{code}</span> is filled in.
        </p>
      )}
    </PageFrame>
  );
}
