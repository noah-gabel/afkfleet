// The door (D6): the pages nobody can skip, one quiet page each. Its first ones take the invitation or the
// server's address (FirstScreens.tsx); these come after them. Whoever has a sign-in already gets in from each
// of its pages, and the Owner, whom nobody invited, only ever that way. What's typed stands in the fake world,
// so the prototype's bar can fill it in.
import { type FormEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { StepHead } from "../shared/StepHead";
import { Button, cx } from "../shared/ui";
import { foundIn } from "../shared/world/found";
import { isRefused } from "../shared/world/invitation";
import type { Door as DoorState, SetupAction } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import { readNow, setNow, useNow } from "../today/now";
import { useCountdown } from "../today/useCountdown";
import { ANSWERS } from "./connecting";
import { FirstScreens } from "./FirstScreens";
import { type Change, doorStops, type Frame, PageFrame } from "./Page";
import { PasswordField } from "./PasswordField";
import { Digits, RecoveryCodes, ScanIt } from "./TwoFactor";

/** Which of the door's steps a page belongs to. */
const STOP_OF = {
  connect: "connect",
  "sign-in": "sign-in",
  "2fa": "2fa",
  codes: "codes",
  "log-in": "log-in",
  "log-in-code": "six-digits",
} as const;

export function Door() {
  const { world, act } = useWorld();
  const { setup } = world;
  const { atDoor } = useNow();
  if (setup === null) {
    return null;
  }
  const { door } = setup;
  const send = (step: SetupAction) => act({ type: "setup", step });
  const change: Change = (is) => send({ do: "door", change: is });
  // On the first page, what's typed there says it.
  const isKnown = door.step === "log-in" || door.step === "log-in-code";
  const frame = {
    stops: doorStops(isKnown),
    at: STOP_OF[door.step],
    page: door.step,
  };
  const type = (code: string) => change({ code });
  switch (door.step) {
    case "connect":
      return <FirstScreens frame={frame} door={door} change={change} />;
    case "sign-in":
      return <SignIn frame={frame} door={door} change={change} />;
    case "log-in":
      return <LogIn frame={frame} door={door} change={change} />;
    case "2fa":
      return <SetUp2fa frame={frame} door={door} change={change} />;
    case "codes":
      return (
        // The digits that confirmed 2FA signed the person in too (D6-6): nothing more is asked for.
        <PageFrame {...frame} name="door-codes" title="Recovery codes">
          <RecoveryCodes next="Next: your account" onDone={() => send({ do: "enter" })} />
        </PageFrame>
      );
    case "log-in-code":
      return atDoor === "codes" ? (
        <PageFrame
          {...frame}
          page="codes-over"
          name="door-codes-over"
          title="Six digits"
          footer={
            <Button
              data-name="begin-again"
              size="lg"
              className="flex-1"
              onClick={() => {
                setNow({ atDoor: null });
                change({ step: "log-in", code: "", password: "" });
              }}
            >
              Sign in again
            </Button>
          }
        >
          <Alert name="codes-over" title="The digits were wrong three times.">
            <p>
              Begin again with your password. Then take the digits your phone shows at that moment:
              they change every 30 seconds.
            </p>
          </Alert>
        </PageFrame>
      ) : (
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
          <NoPhone onRight={() => send({ do: "enter" })} />
        </PageFrame>
      );
  }
}

/**
 * 2FA's setup. The server gives it ten minutes from the sign-in on, and six digits that come after that count
 * for nothing: then it begins again with the sign-in, and with another picture.
 */
function SetUp2fa({ frame, door, change }: { frame: Frame; door: DoorState; change: Change }) {
  const { act } = useWorld();
  const [isOver, setOver] = useState(false);
  return (
    <PageFrame
      {...frame}
      page={isOver ? "too-late" : frame.page}
      name="door-2fa"
      title="2FA"
      footer={
        isOver ? (
          <Button
            data-name="log-in-again"
            size="lg"
            className="flex-1"
            onClick={() => change({ step: "log-in", code: "", password: "" })}
          >
            Sign in again
          </Button>
        ) : undefined
      }
    >
      {isOver ? (
        <Alert name="too-late" title="This took too long.">
          <p>Sign in again, and scan the new picture.</p>
          <p className="text-muted-foreground">
            What your phone shows for the old one doesn't count: delete that entry in its app.
          </p>
        </Alert>
      ) : (
        <>
          <ScanIt picture={door.picture} />
          <Digits
            key="first"
            typed={door.code}
            onType={(code) => change({ code })}
            onRight={() =>
              door.isLate ? setOver(true) : act({ type: "setup", step: { do: "finished-sign-in" } })
            }
          />
        </>
      )}
    </PageFrame>
  );
}

const CODE = /^([a-z0-9]{4}-){4}[a-z0-9]{4}$/;

/** The way in without the phone, which the recovery codes are for. */
function NoPhone({ onRight }: { onRight: () => void }) {
  const [isOpen, setOpen] = useState(false);
  const [typed, setTyped] = useState("");
  const isWhole = CODE.test(typed);
  return isOpen ? (
    <form
      data-name="recovery-code"
      className="flex flex-col gap-2 rule-t pt-4"
      onSubmit={(event) => {
        event.preventDefault();
        if (isWhole) {
          onRight();
        }
      }}
    >
      <Field
        name="recovery-code-field"
        label="Or one of your recovery codes"
        hint="Each of them works once."
        problem={null}
      >
        {({ id, describedBy }) => (
          <span className="flex gap-2">
            <input
              id={id}
              type="text"
              autoComplete="off"
              spellCheck={false}
              placeholder="xxxx-xxxx-xxxx-xxxx-xxxx"
              aria-describedby={describedBy}
              value={typed}
              onChange={(event) => setTyped(event.target.value.trim().toLowerCase())}
              className={cx(INPUT, "flex-1 font-mono")}
            />
            <Button data-name="use-recovery-code" disabled={!isWhole} onClick={onRight}>
              Sign in
            </Button>
          </span>
        )}
      </Field>
    </form>
  ) : (
    <Button
      data-name="no-phone"
      variant="link"
      size="sm"
      className="self-start px-0!"
      onClick={() => setOpen(true)}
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

const NAME = /^[a-z0-9][a-z0-9_.-]{2,31}$/i;
const SHORTEST = 12;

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
              onClick={() => change({ step: "connect", text: "", way: "invitation" })}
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

/** The way back in: at a new PC, after 2FA was never finished, and the Owner's only one, also the first time. */
function LogIn({ frame, door, change }: { frame: Frame; door: DoorState; change: Change }) {
  const { world, act } = useWorld();
  const { host } = foundIn(door.text);
  const signIn = world.setup?.signIn;
  const [phase, setPhase] = useState<"idle" | "busy" | "wrong">("idle");
  const [shown, setShown] = useState(false);
  const name = door.name.toLowerCase();
  const { atDoor } = useNow();
  const isBlocked = atDoor === "tries";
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
        if (readNow().atDoor !== "codes") {
          setNow({ atDoor: null });
        }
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
      title={atDoor === "ended" ? "Sign in again" : "Good to see you"}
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
            disabled={!isTyped || isBlocked}
            aria-disabled={phase === "busy"}
            onClick={() => submit()}
          >
            {phase === "busy" ? "Asking the server…" : "Sign in"}
          </Button>
        </>
      }
    >
      <StepHead title={`Sign in at ${host ?? "your server"}`} />
      {atDoor === "ended" ? (
        <p data-name="sign-in-ended" role="status" className="surface-quiet p-3">
          Your sign-in on this PC has ended: it was too old, or somebody ended it from another PC.
          Your bots go on.
        </p>
      ) : null}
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
      {isBlocked ? (
        <TooMany />
      ) : phase === "wrong" ? (
        <Alert name="log-in-wrong" title="Name or password is wrong.">
          <p>If you've never made a sign-in there, go back and paste your invitation.</p>
        </Alert>
      ) : (
        <p className="text-muted-foreground">
          If your 2FA isn't set up yet, that comes next by itself.
        </p>
      )}
    </PageFrame>
  );
}

/** Too many tries: nobody gets in for a while, whatever they type. */
function TooMany() {
  const left = useCountdown(45);
  useEffect(() => {
    if (left === 0) {
      setNow({ atDoor: null });
    }
  }, [left]);
  return (
    <Alert name="too-many-tries" title="Too many tries.">
      <p>You can try again in {left} s.</p>
    </Alert>
  );
}
