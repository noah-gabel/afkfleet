// The door (D6): the pages nobody can skip, one quiet page each. Connect takes the admin's whole message,
// picks the address and the code out of it, and sends nothing before the person has seen both; an address
// alone leads to signing in. Whoever has a sign-in already gets in from each of its pages, and the Owner,
// whom nobody invited, only ever that way. What's typed stands in the fake world, so the prototype's bar can
// fill it in.
import { CircleCheckIcon, FileIcon, TriangleAlertIcon } from "lucide-react";
import { type FormEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { NOT_HERE, useAppWindow } from "../frame/window";
import { StepHead } from "../shared/StepHead";
import { Button, cx } from "../shared/ui";
import { type Found, foundIn } from "../shared/world/found";
import { fingerprintOf, isRefused, isSilent } from "../shared/world/invitation";
import type { Door as DoorState, SetupAction } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { doorStops, guideStops, PageFrame } from "./Page";
import { Tick } from "./Tick";
import { Digits, RecoveryCodes, ScanIt } from "./TwoFactor";

/** How long the fake server takes to answer, and until nobody waits for one that doesn't, in ms. */
const ANSWERS = 900;
const GIVES_UP = 3_500;

type Change = (change: Partial<DoorState>) => void;
type Frame = Pick<Parameters<typeof PageFrame>[0], "hasRail" | "stops" | "at" | "page">;

const stopsOf = (isKnown: boolean, hasRail: boolean) =>
  hasRail ? guideStops(isKnown) : doorStops(isKnown);

/** Which of the door's steps a page belongs to. */
const STOP_OF = {
  connect: "connect",
  "sign-in": "sign-in",
  "2fa": "2fa",
  codes: "codes",
  "next-code": "log-in",
  "log-in": "log-in",
  "log-in-code": "six-digits",
} as const;

/** The door's page. `hasRail`: option A, whose guide goes on after it. */
export function Door({ hasRail }: { hasRail: boolean }) {
  const { world, act } = useWorld();
  const { setup } = world;
  if (setup === null) {
    return null;
  }
  const { door, role } = setup;
  const send = (step: SetupAction) => act({ type: "setup", step });
  const change: Change = (is) => send({ do: "door", change: is });
  // On the first page, what's typed there says it.
  const isKnown = door.step === "log-in" || door.step === "log-in-code";
  const frame = {
    hasRail,
    stops: stopsOf(isKnown, hasRail),
    at: STOP_OF[door.step],
    page: door.step,
  };
  const type = (code: string) => change({ code });
  switch (door.step) {
    case "connect":
      return <Connect frame={frame} door={door} change={change} isOwner={role === "Owner"} />;
    case "sign-in":
      return <SignIn frame={frame} door={door} change={change} />;
    case "log-in":
      return <LogIn frame={frame} door={door} change={change} />;
    case "2fa":
      return (
        <PageFrame {...frame} name="door-2fa" title="2FA">
          <ScanIt />
          <Digits
            key="first"
            typed={door.code}
            onType={type}
            onRight={() => send({ do: "finished-sign-in" })}
          />
        </PageFrame>
      );
    case "codes":
      return (
        <PageFrame {...frame} name="door-codes" title="Recovery codes">
          <RecoveryCodes next="Sign in" onDone={() => change({ step: "next-code" })} />
        </PageFrame>
      );
    case "next-code":
      return (
        <PageFrame {...frame} name="door-next-code" title="Sign in">
          <StepHead
            title="Type the next six digits"
            line="A new code: the one before is used up. Your authenticator app shows the next one within 30 seconds."
          />
          <Digits
            key="next"
            typed={door.code}
            used={door.used}
            onType={type}
            onRight={() => send({ do: "enter" })}
          />
        </PageFrame>
      );
    case "log-in-code":
      return (
        <PageFrame
          {...frame}
          name="door-log-in-code"
          title="Six digits"
          footer={
            <Button
              variant="outline"
              size="lg"
              onClick={() => change({ step: "log-in", code: "", password: "" })}
            >
              Back
            </Button>
          }
        >
          <StepHead
            title="Type the six digits"
            line="Your authenticator app on your phone shows them, new ones every 30 seconds."
          />
          <Digits
            key="log-in"
            typed={door.code}
            onType={type}
            onRight={() => send({ do: "enter" })}
          />
          <NoPhone />
        </PageFrame>
      );
  }
}

/** The way in without the phone, which the recovery codes are for. */
function NoPhone() {
  const { note } = useAppWindow();
  return (
    <Button
      data-name="no-phone"
      variant="link"
      size="sm"
      className="self-start px-0!"
      onClick={() => note(`Typing a recovery code instead: ${NOT_HERE.toLowerCase()}`)}
    >
      I don't have my phone, I have a recovery code
    </Button>
  );
}

/** What stands in a field's place of trouble: the page's own alert, with a way on in it. */
function Alert({ name, title, children }: { name: string; title: ReactNode; children: ReactNode }) {
  return (
    <div data-name={name} role="alert" className="flex flex-col items-start gap-1 surface-alert">
      <p className="font-semibold">{title}</p>
      {children}
    </div>
  );
}

/** Whether the fleet's own certificate is settled, or what's missing for that. */
type CertificateIs = "none" | "wanted" | "uncompared" | "other" | "same";

/** One field for the whole message, or for the address alone. */
function Connect({
  frame,
  door,
  change,
  isOwner,
}: {
  frame: Frame;
  door: DoorState;
  change: Change;
  isOwner: boolean;
}) {
  const { act } = useWorld();
  const found = foundIn(door.text);
  const { address, host, code, fingerprints, unusable } = found;
  const [isBusy, setBusy] = useState(false);
  /** The address nobody answered at. */
  const [silentAt, setSilentAt] = useState<string | null>(null);
  /** The person said that they have a sign-in: the code isn't asked for any more. */
  const [saidKnown, setKnown] = useState(false);
  const [compared, setCompared] = useState(false);
  const [hasFile, setHasFile] = useState(false);
  const isKnown = isOwner || saidKnown;
  const toLogIn = isKnown || code === null;
  const certificate: CertificateIs =
    door.file === null
      ? fingerprints.length > 0 || hasFile
        ? "wanted"
        : "none"
      : fingerprints.length > 0
        ? fingerprints.includes(fingerprintOf(door.file))
          ? "same"
          : "other"
        : compared
          ? "same"
          : "uncompared";
  useEffect(() => {
    if (!isBusy || address === null) {
      return;
    }
    const silent = isSilent(address);
    const timer = window.setTimeout(
      () => {
        setBusy(false);
        if (silent) {
          setSilentAt(address);
        } else {
          act({
            type: "setup",
            step: { do: "door", change: { step: toLogIn ? "log-in" : "sign-in" } },
          });
        }
      },
      silent ? GIVES_UP : ANSWERS,
    );
    return () => window.clearTimeout(timer);
  }, [isBusy, address, toLogIn, act]);
  const isEmpty = door.text.trim() === "";
  const isReady = address !== null && (certificate === "none" || certificate === "same");
  const connect = (event?: FormEvent) => {
    event?.preventDefault();
    if (isReady && !isBusy) {
      setBusy(true);
    }
  };
  const field = {
    spellCheck: false,
    autoComplete: "off",
    readOnly: isBusy,
    value: door.text,
    onChange: (event: { target: { value: string } }) => change({ text: event.target.value }),
  };
  return (
    <PageFrame
      {...frame}
      stops={stopsOf(isKnown || (address !== null && code === null), frame.hasRail)}
      name="door-connect"
      title="Connect"
      footer={
        isBusy ? (
          <>
            <Button
              key="cancel"
              data-name="cancel-waiting"
              variant="outline"
              size="lg"
              onClick={() => setBusy(false)}
            >
              Cancel
            </Button>
            <p role="status" className="flex flex-1 items-center text-muted-foreground">
              Connecting to {host}…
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
              ? isKnown
                ? "Type the address first"
                : "Paste the invitation first"
              : unusable !== null
                ? "This can't be used"
                : address === null
                  ? "There's no address in it"
                  : certificate === "wanted"
                    ? "Choose the certificate file first"
                    : certificate === "uncompared"
                      ? "Compare the fingerprint first"
                      : certificate === "other"
                        ? "That's another certificate"
                        : silentAt === address
                          ? "Try again"
                          : toLogIn
                            ? "Connect and sign in"
                            : "Connect"}
          </Button>
        )
      }
    >
      <form className="flex flex-col gap-1" onSubmit={connect}>
        <Field
          name="invitation-field"
          label={
            isOwner
              ? "Your server's address"
              : isKnown
                ? "The server's address"
                : "Paste the whole message your admin sent you"
          }
          hint={
            isOwner
              ? "The one you gave it when you set it up, like https://fleet.example.com."
              : isKnown
                ? "Like https://fleet.example.com. It stood in your invitation."
                : undefined
          }
          problem={
            isEmpty || address !== null || unusable !== null
              ? null
              : "There's no server address in it. It begins with https://."
          }
        >
          {({ id, describedBy, invalid }) => {
            const ids = { id, "aria-describedby": describedBy, "aria-invalid": invalid };
            return isKnown ? (
              <input type="text" {...ids} {...field} className={cx(INPUT, "w-full font-mono")} />
            ) : (
              <textarea
                rows={3}
                {...ids}
                {...field}
                className={cx(INPUT, "h-auto w-full resize-none py-2 text-note")}
              />
            );
          }}
        </Field>
        <div className="flex flex-wrap gap-x-5">
          {isOwner ? null : (
            <Button
              data-name="has-sign-in"
              variant="link"
              size="sm"
              className="px-0!"
              onClick={() => setKnown(!isKnown)}
            >
              {isKnown ? "I have an invitation" : "I have a sign-in already"}
            </Button>
          )}
          {fingerprints.length > 0 ? null : (
            <Button
              data-name="has-certificate"
              variant="link"
              size="sm"
              className="px-0!"
              aria-expanded={certificate !== "none"}
              onClick={() => {
                setHasFile(!hasFile);
                change({ file: null });
              }}
            >
              {isOwner
                ? "My server has a certificate of its own"
                : "My admin sent a certificate file"}
            </Button>
          )}
        </div>
      </form>
      <FoundIt
        found={found}
        isSilent={address !== null && silentAt === address}
        isKnown={isKnown}
      />
      <Certificate
        is={certificate}
        of={door.file === null ? null : fingerprintOf(door.file)}
        inInvitation={fingerprints}
        isOwner={isOwner}
        compared={compared}
        onCompared={setCompared}
        onChoose={() => {
          setCompared(false);
          // The wrong one comes from the prototype's bar; choosing again is the fleet's own.
          change({ file: door.file === "same" ? null : "same" });
        }}
      />
      {isOwner || unusable !== null ? null : (
        <div data-name="only-known-fleets" className="flex flex-col gap-1">
          <p>
            Only connect to a fleet run by someone you know. It will keep a sign-in for your bot's
            Minecraft account.
          </p>
          {isKnown ? null : (
            <p>If you didn't expect this invitation, ask the person who sent it another way.</p>
          )}
        </div>
      )}
    </PageFrame>
  );
}

/** What was found, before anything is sent; in its place, that it can't be used or that nobody answers. */
function FoundIt({
  found: { host, code, unusable },
  isSilent,
  isKnown,
}: {
  found: Found;
  isSilent: boolean;
  isKnown: boolean;
}) {
  const isBad = isSilent || unusable !== null;
  return (
    <div
      data-name={unusable !== null ? "cant-use-it" : isSilent ? "no-answer" : "found-in-invitation"}
      aria-live="polite"
      className={cx(
        "flex min-h-24 flex-col gap-0.5",
        isBad ? "surface-alert" : "justify-center surface-quiet px-3 py-2",
      )}
    >
      {unusable !== null ? (
        <>
          <p className="font-semibold wrap-anywhere">{unusable.what}</p>
          <p>{unusable.tries}</p>
        </>
      ) : host === null ? (
        <p className="mx-auto max-w-xs text-center text-muted-foreground">
          {isKnown
            ? "The server's name stands here before anything is sent."
            : "afkfleet finds the server and the code in it, and shows them here before anything is sent."}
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
              {isKnown
                ? "Check your internet, and that the server is running."
                : "Check your internet. If that works, ask who invited you."}
            </p>
          ) : isKnown ? null : code === null ? (
            <p>
              There's no invite code in it. That's right if you have a sign-in there. If you don't,
              paste the whole message.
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

/** For a server with a certificate of its own: once it's asked for, or where the invitation says so. */
function Certificate({
  is,
  of,
  inInvitation,
  isOwner,
  compared,
  onCompared,
  onChoose,
}: {
  is: CertificateIs;
  /** The chosen file's fingerprint; null while there's none. */
  of: string | null;
  inInvitation: readonly string[];
  isOwner: boolean;
  compared: boolean;
  onCompared: (on: boolean) => void;
  onChoose: () => void;
}) {
  const isTold = inInvitation.length > 0;
  if (is === "none") {
    return null;
  }
  return (
    <div data-name="certificate" className="flex flex-col items-start gap-2 surface-quiet p-3">
      {isTold ? <p className="font-semibold">This server has a certificate of its own</p> : null}
      <p>
        {isOwner
          ? "Choose the CA file from your server. afkfleet then trusts this server by it."
          : "Only choose a file your admin gave you. afkfleet then trusts this server by it."}
      </p>
      <Button
        data-name="choose-certificate"
        variant="outline"
        size="sm"
        aria-label={of === null ? undefined : "fleet-ca.crt: choose another file"}
        onClick={onChoose}
      >
        <FileIcon aria-hidden />
        {of === null ? "Choose the file" : "fleet-ca.crt"}
      </Button>
      {of === null ? null : (
        <>
          <dl data-name="fingerprints" className="flex w-full flex-col gap-2">
            <Fingerprint name="The file's fingerprint" of={[of]} />
            {isTold ? <Fingerprint name="The invitation's fingerprint" of={inInvitation} /> : null}
          </dl>
          {isTold ? (
            <p
              data-name="fingerprints-compared"
              aria-live="polite"
              className="flex items-start gap-2 font-semibold"
            >
              {is === "same" ? (
                <CircleCheckIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-success" />
              ) : (
                <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
              )}
              {is === "same"
                ? "They're the same."
                : "They're not the same. Don't use this file. Ask who sent it, another way than this message."}
            </p>
          ) : (
            <Tick name="compared-fingerprint" on={compared} onChange={onCompared}>
              {isOwner
                ? "It's the same as on my server"
                : "I've compared it with my admin's, and it's the same"}
            </Tick>
          )}
        </>
      )}
    </div>
  );
}

function Fingerprint({ name, of }: { name: string; of: readonly string[] }) {
  return (
    <div className="flex flex-col">
      <dt className="text-note text-muted-foreground">{name}</dt>
      {of.map((one) => (
        <dd key={one} data-name="fingerprint" className="font-mono text-note break-all select-text">
          {one}
        </dd>
      ))}
    </div>
  );
}

const NAME = /^[a-z0-9][a-z0-9_.-]{2,31}$/i;
const SHORTEST = 12;

/** A password's field, with a way to see what was typed. */
function PasswordField({
  name,
  label,
  hint,
  problem,
  shown,
  onShow,
  value,
  onChange,
}: {
  name: string;
  label: string;
  hint?: string;
  problem: string | null;
  shown: boolean;
  /** Left out where another field's button shows this one too. */
  onShow?: () => void;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <Field name={name} label={label} hint={hint} problem={problem}>
      {({ id, describedBy, invalid }) => (
        <span className="flex gap-2">
          <input
            id={id}
            type={shown ? "text" : "password"}
            autoComplete="off"
            aria-describedby={describedBy}
            aria-invalid={invalid}
            value={value}
            onChange={(event) => onChange(event.target.value)}
            className={cx(INPUT, "flex-1")}
          />
          {onShow === undefined ? null : (
            <Button
              variant="outline"
              aria-label={shown ? "Hide the password" : "Show the password"}
              onClick={onShow}
            >
              {shown ? "Hide" : "Show"}
            </Button>
          )}
        </span>
      )}
    </Field>
  );
}

function NameField({
  hint,
  problem,
  value,
  onChange,
}: {
  hint?: string;
  problem: string | null;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <Field name="sign-in-name" label="Name" hint={hint} problem={problem}>
      {({ id, describedBy, invalid }) => (
        <input
          id={id}
          type="text"
          autoComplete="off"
          spellCheck={false}
          aria-describedby={describedBy}
          aria-invalid={invalid}
          value={value}
          onChange={(event) => onChange(event.target.value.trim())}
          className={cx(INPUT, "w-full")}
        />
      )}
    </Field>
  );
}

/** A name and a password. Whether the invite still counts is known only now, when it's used. */
function SignIn({ frame, door, change }: { frame: Frame; door: DoorState; change: Change }) {
  const { world, act } = useWorld();
  const { host, code } = foundIn(door.text);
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
          : act({ type: "setup", step: { do: "made-sign-in" } }),
      ANSWERS,
    );
    return () => window.clearTimeout(timer);
  }, [phase, code, act]);
  const isTaken = world.people.some(
    (one) => one.name !== world.me && one.name === door.name.toLowerCase(),
  );
  const wrong = {
    name: !NAME.test(door.name)
      ? "3 to 32 letters, digits, or . _ and -, with a letter or a digit first."
      : isTaken
        ? "Somebody on this server has that name."
        : null,
    password: door.password.length < SHORTEST ? `At least ${SHORTEST} characters.` : null,
    again: door.again !== door.password ? "The two passwords aren't the same." : null,
  };
  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    setTried(true);
    const first = [wrong.name, wrong.password, wrong.again].findIndex((one) => one !== null);
    if (first >= 0) {
      // To the field that's wrong, the first of them.
      form.current?.querySelectorAll("input")[first]?.focus();
    } else if (phase !== "busy") {
      setPhase("busy");
    }
  };
  const logIn = () => change({ step: "log-in", password: "", again: "" });
  return (
    <PageFrame
      {...frame}
      name="door-sign-in"
      title="Your sign-in"
      footer={
        phase === "refused" ? (
          <>
            <Button
              key="again"
              data-name="another-invitation"
              variant="outline"
              size="lg"
              className="flex-1"
              onClick={() => change({ step: "connect", text: "" })}
            >
              Paste another invitation
            </Button>
            <Button
              key="instead"
              data-name="sign-in-instead"
              size="lg"
              className="flex-1"
              onClick={logIn}
            >
              Sign in
            </Button>
          </>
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
      {phase === "refused" ? (
        <Alert name="invite-refused" title="The server doesn't take your invite.">
          <p>If you made your sign-in already, sign in.</p>
          <p>
            If you didn't: it was used, taken back, or is too old. Ask who invited you for a new
            one.
          </p>
        </Alert>
      ) : (
        <>
          <StepHead
            title="Choose a name and a password"
            line={`They're for ${host ?? "this server"}, not for Minecraft or Microsoft.`}
          />
          <form ref={form} className="flex flex-col gap-3" onSubmit={submit}>
            <NameField
              hint="Others on this server see it."
              problem={tried ? wrong.name : null}
              value={door.name}
              onChange={(name) => change({ name })}
            />
            <PasswordField
              name="sign-in-password"
              label="Password"
              hint={`At least ${SHORTEST} characters. A few words in a row are easy to remember.`}
              problem={tried ? wrong.password : null}
              shown={shown}
              onShow={() => setShown(!shown)}
              value={door.password}
              onChange={(password) => change({ password })}
            />
            <PasswordField
              name="sign-in-again"
              label="The same password again"
              problem={
                tried || (door.again !== "" && !door.password.startsWith(door.again))
                  ? wrong.again
                  : null
              }
              shown={shown}
              value={door.again}
              onChange={(again) => change({ again })}
            />
            <button type="submit" hidden aria-hidden tabIndex={-1} />
          </form>
          <div className="flex flex-wrap items-center justify-between gap-x-3">
            <p data-name="invite-filled-in" className="text-note text-muted-foreground">
              Your invite <span className="font-mono text-foreground">{code}</span> is filled in.
            </p>
            <Button
              data-name="has-sign-in"
              variant="link"
              size="sm"
              className="px-0!"
              onClick={logIn}
            >
              I have a sign-in already
            </Button>
          </div>
        </>
      )}
    </PageFrame>
  );
}

/** The way back in: at a new PC, after 2FA was never finished, and the Owner's only one. */
function LogIn({ frame, door, change }: { frame: Frame; door: DoorState; change: Change }) {
  const { world, act } = useWorld();
  const { host } = foundIn(door.text);
  const signIn = world.setup?.signIn;
  const [phase, setPhase] = useState<"idle" | "busy" | "wrong">("idle");
  const [shown, setShown] = useState(false);
  const name = door.name.toLowerCase();
  const isRight =
    signIn !== undefined && signIn.is !== "none" && (signIn.name === null || signIn.name === name);
  const isMade = signIn?.is === "made";
  useEffect(() => {
    if (phase !== "busy") {
      return;
    }
    const timer = window.setTimeout(() => {
      if (!isRight) {
        setPhase("wrong");
      } else if (isMade) {
        act({ type: "setup", step: { do: "made-sign-in" } });
      } else {
        act({ type: "setup", step: { do: "door", change: { step: "log-in-code", code: "" } } });
      }
    }, ANSWERS);
    return () => window.clearTimeout(timer);
  }, [phase, isRight, isMade, act]);
  const isTyped = name !== "" && door.password !== "";
  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    if (isTyped && phase !== "busy") {
      setPhase("busy");
    }
  };
  const type = (typed: Partial<DoorState>) => {
    setPhase("idle");
    change(typed);
  };
  return (
    <PageFrame
      {...frame}
      name="door-log-in"
      title="Sign in"
      footer={
        <>
          <Button
            variant="outline"
            size="lg"
            onClick={() => (phase === "busy" ? setPhase("idle") : change({ step: "connect" }))}
          >
            {phase === "busy" ? "Cancel" : "Back"}
          </Button>
          <Button
            data-name="log-in"
            size="lg"
            className="flex-1"
            disabled={!isTyped}
            aria-disabled={phase === "busy"}
            onClick={() => submit()}
          >
            {phase === "busy" ? "Asking the server…" : "Sign in"}
          </Button>
        </>
      }
    >
      <StepHead title={`Sign in at ${host ?? "your server"}`} />
      <form className="flex flex-col gap-3" onSubmit={submit}>
        <NameField problem={null} value={door.name} onChange={(typed) => type({ name: typed })} />
        <PasswordField
          name="sign-in-password"
          label="Password"
          problem={null}
          shown={shown}
          onShow={() => setShown(!shown)}
          value={door.password}
          onChange={(password) => type({ password })}
        />
        <button type="submit" hidden aria-hidden tabIndex={-1} />
      </form>
      {phase === "wrong" ? (
        <Alert name="log-in-wrong" title="Name or password is wrong.">
          <p>If you've never made a sign-in there, go back and paste your invitation.</p>
        </Alert>
      ) : (
        <p className="text-muted-foreground">
          If you closed afkfleet before your 2FA was set up, that comes next by itself.
        </p>
      )}
    </PageFrame>
  );
}
