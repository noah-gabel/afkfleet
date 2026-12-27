// The first screens (D6), before anybody is signed in. The first one has the name, alive and
// large, one line that says what this is, and two ways in that weigh the same. Each leads to a page with one
// thing on it. A pasted invitation is answered at once: the field gives way to what was found in it, and
// everything else, a certificate, whom to trust, stands there once it's needed. What the door takes and refuses
// is the same as before (found.ts), and so is what's sent: nothing, until the person has seen the server's name.
import { CircleCheckIcon, KeyRoundIcon, type LucideIcon, MailOpenIcon } from "lucide-react";
import {
  type FormEvent,
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { Logo, Wordmark } from "../shared/Brand";
import { BotHead } from "../shared/icons";
import { arrive, arriveInOrder } from "../shared/motion/acts";
import { Button, cx } from "../shared/ui";
import { type Found, foundIn } from "../shared/world/found";
import { fingerprintsOf } from "../shared/world/invitation";
import type { Door } from "../shared/world/setup";
import { Certificate } from "./Certificate";
import { useConnecting } from "./connecting";
import { type Change, doorStops, type Frame, PageFrame } from "./Page";
import { Travels } from "./Travels";

interface Parts {
  frame: Frame;
  door: Door;
  change: Change;
}

export function FirstScreens(parts: Parts) {
  const { way, text } = parts.door;
  if (way === "sign-in") {
    return <Address {...parts} />;
  }
  // Pasted before either way was chosen: that says which one it is.
  return way === "invitation" || text.trim() !== "" ? (
    <Invitation {...parts} />
  ) : (
    <Hello change={parts.change} />
  );
}

/** Three of the heads the app draws, each looking different. */
const HEADS = ["Miner_2", "AfkBot1", "BerryBot"];

function Hello({ change }: { change: Change }) {
  const page = useRef<HTMLElement>(null);
  const heads = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    arriveInOrder(page.current?.querySelectorAll("[data-comes]") ?? []);
    if (heads.current !== null) {
      for (const [nth, head] of [...heads.current.children].entries()) {
        if (head instanceof HTMLElement) {
          arrive(head, { wait: 320 + nth * 60 });
        }
      }
    }
  }, []);
  // The invitation is in the clipboard by now: it can be pasted right here.
  useEffect(() => {
    const paste = (event: ClipboardEvent) => {
      const text = event.clipboardData?.getData("text") ?? "";
      if (text.trim() !== "") {
        event.preventDefault();
        change({ text, way: "invitation" });
      }
    };
    window.addEventListener("paste", paste);
    return () => window.removeEventListener("paste", paste);
  }, [change]);
  return (
    <main
      ref={page}
      data-name="door-hello"
      className="@container/page relative flex h-full flex-col items-center overflow-hidden px-6 pt-6"
    >
      <div className="flex min-h-0 w-full max-w-xl flex-1 flex-col items-center justify-center gap-9">
        <div className="flex flex-col items-center gap-5 text-center">
          <Travels name="mark">
            <Logo size={104} alive />
          </Travels>
          <h1 className="text-[calc(var(--size-hero)*1.7)] leading-none tracking-tight">
            <Travels name="word">
              <Wordmark />
            </Travels>
          </h1>
          <p data-comes data-name="what-it-is" className="type-title font-normal! text-balance">
            You go to bed. Your bots keep playing Minecraft.
          </p>
        </div>
        <div className="grid w-full gap-3 @min-[30rem]/page:grid-cols-2">
          <WayIn
            name="way-invitation"
            icon={MailOpenIcon}
            title="I have an invitation"
            onClick={() => change({ way: "invitation" })}
          >
            Copied the message already? Ctrl+V works right here
          </WayIn>
          <WayIn
            name="way-sign-in"
            icon={KeyRoundIcon}
            title="I have a sign-in already"
            onClick={() => change({ way: "sign-in" })}
          >
            You made one on another PC, or the server is yours
          </WayIn>
        </div>
      </div>
      {/* They look over the window's edge: the ones that keep playing. */}
      <span ref={heads} aria-hidden="true" data-name="first-heads" className="flex h-9 gap-7">
        {HEADS.map((name) => (
          <span key={name} className="inline-flex">
            <BotHead name={name} className="size-14 rounded-lg" />
          </span>
        ))}
      </span>
    </main>
  );
}

/** One of the two ways in: a large control, and both weigh the same. */
function WayIn({
  name,
  icon: Icon,
  title,
  onClick,
  children,
}: {
  name: string;
  icon: LucideIcon;
  title: string;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      data-comes
      data-name={name}
      onClick={onClick}
      className="flex flex-col items-start gap-3 surface-choice p-4 text-left"
    >
      <Icon aria-hidden className="size-6 text-primary" />
      <span className="flex flex-col gap-0.5">
        <span className="text-base font-semibold">{title}</span>
        <span className="text-note text-muted-foreground">{children}</span>
      </span>
    </button>
  );
}

/** The whole message, and then what's in it. */
function Invitation({ frame, door, change }: Parts) {
  const found = foundIn(door.text);
  /** Typed by hand it's looked at once the person says so, not in the middle of a word. */
  const [isTyping, setTyping] = useState(false);
  const field = useRef<HTMLTextAreaElement>(null);
  const { address, code, fingerprints, unusable } = found;
  const isFound = address !== null && !isTyping;
  const connecting = useConnecting(door, found, code === null);
  useEffect(() => {
    if (!isFound) {
      field.current?.focus({ preventScroll: true });
    }
  }, [isFound]);
  const page = isFound ? "found" : "paste";
  const toField = () => {
    setTyping(false);
    change({ text: "", way: "invitation", file: null });
  };
  if (isFound) {
    const isAddress = code === null;
    return (
      <PageFrame
        {...frame}
        page={page}
        stops={doorStops(isAddress)}
        name="door-found"
        title={isAddress ? "There's no invite code in it" : "You're invited"}
        footer={
          <Connecting connecting={connecting} found={found} toLogIn={isAddress} onBack={toField} />
        }
      >
        {/* A fleet with a certificate of its own asks for something: that has to be in sight. */}
        {fingerprints.length > 0 ? null : (
          <p className="text-muted-foreground">
            {isAddress
              ? "That's right if you have a sign-in there. If you don't, go back and paste the whole message."
              : connecting.isSilent || connecting.isUntrusted
                ? "This is what's in the message."
                : "This is what's in the message. Nothing was sent yet."}
          </p>
        )}
        <TheHost found={found} is={connecting} isKnown={isAddress}>
          {/* No role: the app could only repeat what a pasted text claims (D6-11). */}
          {isAddress ? null : (
            <p data-name="its-code" className="flex items-start gap-2 font-semibold">
              <CircleCheckIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-success" />
              <span>
                Invite code found:{" "}
                <span data-name="invite-code" className="font-mono">
                  {code}
                </span>
              </span>
            </p>
          )}
        </TheHost>
        <OwnCertificate
          connecting={connecting}
          door={door}
          inInvitation={fingerprints}
          words="My admin sent a certificate file"
          whose="theirs"
        />
      </PageFrame>
    );
  }
  const isEmpty = door.text.trim() === "";
  const look = (event?: FormEvent) => {
    event?.preventDefault();
    if (address !== null) {
      setTyping(false);
    }
  };
  return (
    <PageFrame
      {...frame}
      page={page}
      stops={doorStops(false)}
      name="door-paste"
      title="Paste your invitation"
      footer={
        <>
          <Button
            data-name="to-hello"
            variant="outline"
            size="lg"
            onClick={() => change({ text: "", way: null })}
          >
            Back
          </Button>
          {address === null ? null : (
            <Button data-name="look-at-it" size="lg" className="flex-1" onClick={() => look()}>
              Next
            </Button>
          )}
        </>
      }
    >
      <form className="flex flex-col gap-3" onSubmit={look}>
        <Field
          name="invitation-field"
          label="The whole message your admin sent you"
          problem={
            isEmpty || address !== null || unusable !== null
              ? null
              : "There's no server address in it. It begins with https://."
          }
        >
          {({ id, describedBy, invalid }) => (
            <textarea
              ref={field}
              id={id}
              rows={7}
              spellCheck={false}
              autoComplete="off"
              placeholder="You're invited to afkfleet. …"
              aria-describedby={describedBy}
              aria-invalid={invalid || unusable !== null}
              value={door.text}
              // The whole message at once, in place of what stood there: a wrong one isn't mixed with it.
              onPaste={(event) => {
                event.preventDefault();
                setTyping(false);
                change({ text: event.clipboardData.getData("text") });
              }}
              onChange={(event) => {
                setTyping(true);
                change({ text: event.target.value });
              }}
              className={cx(INPUT, "h-auto w-full resize-none py-2 text-note")}
            />
          )}
        </Field>
      </form>
      <CantUseIt found={found} />
    </PageFrame>
  );
}

/** For whoever has a sign-in: the server's address, and what that leads to right under it. */
function Address({ frame, door, change }: Parts) {
  const found = foundIn(door.text);
  const { address, fingerprints, unusable } = found;
  const connecting = useConnecting(door, found, true);
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => field.current?.focus({ preventScroll: true }), []);
  const isEmpty = door.text.trim() === "";
  return (
    <PageFrame
      {...frame}
      page="address"
      stops={doorStops(true)}
      name="door-address"
      title="Where's your sign-in?"
      footer={
        <Connecting
          connecting={connecting}
          found={found}
          toLogIn
          onBack={() => change({ text: "", way: null, file: null })}
        />
      }
    >
      <form
        onSubmit={(event) => {
          event.preventDefault();
          connecting.connect();
        }}
      >
        <Field
          name="invitation-field"
          label="The server's address"
          hint="Like https://fleet.example.com. It stood in your invitation, or ask your admin: it's under Connection in their afkfleet. If the server is yours, you gave it that address."
          problem={
            isEmpty || address !== null || unusable !== null
              ? null
              : "There's no server address in it. It begins with https://."
          }
        >
          {({ id, describedBy, invalid }) => (
            <input
              ref={field}
              id={id}
              type="text"
              spellCheck={false}
              autoComplete="off"
              readOnly={connecting.isBusy}
              aria-describedby={describedBy}
              aria-invalid={invalid || unusable !== null}
              value={door.text}
              // Another address is another server: the file was for the one before.
              onChange={(event) => change({ text: event.target.value, file: null })}
              className={cx(INPUT, "w-full font-mono")}
            />
          )}
        </Field>
      </form>
      <CantUseIt found={found} />
      {address === null ? null : <TheHost found={found} is={connecting} isKnown />}
      {address === null ? null : (
        <OwnCertificate
          connecting={connecting}
          door={door}
          inInvitation={fingerprints}
          words="The server has a certificate of its own"
          whose="either"
        />
      )}
    </PageFrame>
  );
}

/** What's wrong with what was pasted, in the place where it would have been answered. */
function CantUseIt({ found: { unusable } }: { found: Found }) {
  const box = useRef<HTMLDivElement>(null);
  const isWrong = unusable !== null;
  useLayoutEffect(() => {
    if (isWrong && box.current !== null) {
      arrive(box.current);
    }
  }, [isWrong]);
  return (
    <div
      ref={box}
      data-name="cant-use-it"
      aria-live="polite"
      className={cx("flex flex-col gap-0.5", isWrong ? "surface-alert" : "hidden")}
    >
      {unusable === null ? null : (
        <>
          <p className="font-semibold wrap-anywhere">{unusable.what}</p>
          <p>{unusable.tries}</p>
        </>
      )}
    </div>
  );
}

/**
 * The server that's connected to, large, and beside it whom to trust. The same place says that it's silent, or
 * that its certificate isn't trusted: then the certificate under it is what's to be done.
 */
function TheHost({
  found: { host },
  is: { isSilent, isUntrusted },
  isKnown,
  children = null,
}: {
  found: Found;
  is: Pick<Connecting, "isSilent" | "isUntrusted">;
  /** Whoever connects has a sign-in there. */
  isKnown: boolean;
  children?: ReactNode;
}) {
  const box = useRef<HTMLElement>(null);
  const isWrong = isUntrusted || isSilent;
  // It's the answer to what was pasted: the server's name first, then the rest.
  useLayoutEffect(() => {
    if (box.current !== null) {
      arrive(box.current, { what: "word" });
      arriveInOrder(box.current.children, { wait: 60 });
    }
  }, []);
  return (
    <section
      ref={box}
      data-name={isUntrusted ? "not-trusted" : isSilent ? "no-answer" : "found-in-invitation"}
      aria-live="polite"
      className={cx("flex flex-col gap-3", isWrong ? "surface-alert" : "surface-quiet p-4")}
    >
      <div>
        <p className={isWrong ? "font-semibold" : "text-note text-muted-foreground"}>
          {isUntrusted
            ? "This server's certificate isn't trusted"
            : isSilent
              ? "Nobody answers at"
              : "You connect to"}
        </p>
        <p data-name="fleet-address" className="font-mono type-hero break-all">
          {host}
        </p>
      </div>
      {isUntrusted ? (
        <p>
          It answers, but this PC can't tell that it's the right one. A fleet with a certificate of
          its own has a file for that.
        </p>
      ) : isSilent ? (
        <p>
          {isKnown
            ? "Check your internet, and that the server is running."
            : "Check your internet. If that works, ask who invited you."}
        </p>
      ) : (
        children
      )}
      {/* It was read before the server was asked, and stands here again once its certificate is settled. */}
      {isUntrusted ? null : (
        <div data-name="only-known-fleets" className="flex flex-col gap-1 rule-t pt-3">
          <p>
            Only connect to a fleet run by someone you know{isKnown ? ", or your own" : ""}. It will
            keep a sign-in for your bot's Minecraft account.
          </p>
          {isKnown ? null : (
            <p>If you didn't expect this invitation, ask the person who sent it another way.</p>
          )}
        </div>
      )}
    </section>
  );
}

type Connecting = ReturnType<typeof useConnecting>;

/** The certificate, once the invitation or the person says that there's one. */
function OwnCertificate({
  connecting,
  door,
  inInvitation,
  words,
  whose,
}: {
  connecting: Connecting;
  door: Door;
  inInvitation: readonly string[];
  words: string;
  whose: "theirs" | "either";
}) {
  const { certificate } = connecting;
  const box = useRef<HTMLDivElement>(null);
  const before = useRef(certificate);
  // What came of the file stands under it, and in a small window that's below the page's edge.
  useEffect(() => {
    if (before.current !== certificate) {
      before.current = certificate;
      box.current?.scrollIntoView({ block: "end" });
    }
  }, [certificate]);
  return (
    <>
      <div ref={box} className="empty:hidden">
        <Certificate
          is={certificate}
          of={door.file === null ? null : fingerprintsOf(door.file)}
          inInvitation={inInvitation}
          whose={whose}
          isPasted={connecting.isPasted}
          onAccept={connecting.accept}
          onChoose={connecting.chooseFile}
          onPaste={connecting.pasteText}
        />
      </div>
      {/* A server that isn't trusted has shown that it needs one. */}
      {inInvitation.length > 0 || connecting.isUntrusted ? null : (
        <Button
          data-name="has-certificate"
          variant="link"
          size="sm"
          className="self-start px-0!"
          aria-expanded={certificate !== "none"}
          onClick={connecting.askForFile}
        >
          {words}
        </Button>
      )}
    </>
  );
}

/** Back and on, and while the server is asked, what it waits for and the way out. */
function Connecting({
  connecting: { isBusy, isReady, isSilent, certificate, connect, cancel },
  found: { host, address, unusable },
  toLogIn,
  onBack,
}: {
  connecting: Connecting;
  found: Found;
  toLogIn: boolean;
  onBack: () => void;
}) {
  if (isBusy) {
    return (
      <>
        <Button
          key="cancel"
          data-name="cancel-waiting"
          variant="outline"
          size="lg"
          onClick={cancel}
        >
          Cancel
        </Button>
        <p role="status" className="flex flex-1 items-center text-muted-foreground">
          Connecting to {host}…
        </p>
      </>
    );
  }
  return (
    <>
      <Button key="back" data-name="connect-back" variant="outline" size="lg" onClick={onBack}>
        Back
      </Button>
      <Button
        key="connect"
        data-name="connect"
        size="lg"
        className="flex-1"
        disabled={!isReady}
        onClick={connect}
      >
        {unusable !== null
          ? "This can't be used"
          : address === null
            ? "Type the address first"
            : certificate === "wanted"
              ? "Choose the certificate file first"
              : certificate === "uncompared"
                ? "Compare the fingerprints first"
                : certificate === "other"
                  ? "That's another certificate"
                  : certificate === "more"
                    ? "There's one too many in the file"
                    : isSilent
                      ? "Try again"
                      : toLogIn
                        ? "Connect and sign in"
                        : "Connect"}
      </Button>
    </>
  );
}
