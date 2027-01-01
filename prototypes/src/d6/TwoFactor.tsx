// 2FA (D6): the picture for the phone, the six boxes, then the recovery codes. The picture is drawn here
// and leads nowhere, and every key and code is made up. One sees that the digits are right before the page
// goes on, and that the codes are safe once the person says so.
import { CheckIcon } from "lucide-react";
import {
  type ClipboardEvent,
  type KeyboardEvent,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { CopyOut } from "../d9/CopyOut";
import { arriveInOrder } from "../shared/motion/acts";
import { Become } from "../shared/motion/Become";
import { drive } from "../shared/motion/engine";
import { mannerOf } from "../shared/motion/styles";
import { StepHead } from "../shared/StepHead";
import { Button } from "../shared/ui";
import { Tick } from "./Tick";

/** Each picture has a key of its own. */
const keyOf = (picture: number) => `DEMO DEMO DEMO DEM${LETTERS.charAt(picture)}`.toUpperCase();
/** The one code the prototype refuses. */
const WRONG = "000000";
const BOXES = [0, 1, 2, 3, 4, 5] as const;
/** A box's push upwards, in pixels a millisecond, and how long right digits are seen, in ms. */
const NOD = 0.16;
const SEEN_RIGHT = 420;

/** What the phone needs, and the picture for it: the `picture`th that was shown. */
export function ScanIt({
  picture,
  canClose = true,
}: {
  picture: number;
  /** Whether closing the app loses nothing: at the door signing in leads back to this page. */
  canClose?: boolean;
}) {
  const [asText, setAsText] = useState(false);
  const key = keyOf(picture);
  return (
    <>
      <StepHead
        title="Scan this with an authenticator app"
        line="That's any app for time-based codes: it shows six digits on your phone, new ones every 30 seconds. Your phone's camera alone won't do. If you have none, install one from your phone's app store first. From now on afkfleet asks for the digits when you sign in."
      />
      <div className="flex flex-wrap items-center gap-4">
        <FakeQr picture={picture} />
        <div className="flex min-w-0 flex-1 basis-48 flex-col items-start gap-2">
          <Button
            data-name="key-as-text"
            variant="link"
            size="sm"
            className="px-0!"
            aria-expanded={asText}
            onClick={() => setAsText(!asText)}
          >
            I can't scan it
          </Button>
          {asText ? (
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-mono select-text">{key}</span>
              <CopyOut name="copy-key" label="Copy" text={key} shown />
            </div>
          ) : null}
          <p data-name="can-close" className="text-note text-muted-foreground">
            {canClose
              ? "You can close afkfleet meanwhile. Signing in leads back here."
              : "Your old phone's digits count until the new ones were right."}
          </p>
        </div>
      </div>
    </>
  );
}

/** Six boxes for the phone's six digits. The sixth goes on by itself. */
export function Digits({
  typed,
  onType,
  onRight,
}: {
  typed: string;
  onType: (typed: string) => void;
  onRight: () => void;
}) {
  const row = useRef<HTMLDivElement>(null);
  const isWrong = typed === WRONG;
  // However they came in: typed, pasted, or from the prototype's bar.
  const right = useRef(onRight);
  right.current = onRight;
  const isRight = typed.length === 6 && !isWrong;
  useEffect(() => {
    const boxes = row.current;
    if (!isRight || boxes === null) {
      return;
    }
    const manner = mannerOf(boxes);
    if (manner.reduced) {
      right.current();
      return;
    }
    // One box after the other nods, and then the page goes on.
    for (const [at, box] of [...boxes.querySelectorAll("input")].entries()) {
      drive(box, { y: { push: -NOD, spring: manner.spring("go"), wait: manner.beat(at * 35) } });
    }
    const timer = window.setTimeout(() => right.current(), manner.beat(SEEN_RIGHT));
    return () => window.clearTimeout(timer);
  }, [isRight]);
  const focus = (at: number) =>
    row.current?.querySelectorAll("input")[Math.max(0, Math.min(5, at))]?.focus();
  /** `digits` go in from the box `at` on. */
  const put = (at: number, digits: string) => {
    onType((typed.slice(0, at) + digits + typed.slice(at + digits.length)).slice(0, 6));
    focus(at + digits.length);
  };
  const onPaste = (event: ClipboardEvent) => {
    event.preventDefault();
    const digits = event.clipboardData.getData("text").replace(/\D/g, "").slice(0, 6);
    if (digits !== "") {
      put(0, digits);
    }
  };
  const onKeyDown = (at: number) => (event: KeyboardEvent) => {
    if (event.key === "Backspace") {
      event.preventDefault();
      const gone = at < typed.length ? at : typed.length - 1;
      onType(typed.slice(0, Math.max(0, gone)));
      focus(gone);
    } else if (event.key === "ArrowLeft") {
      focus(at - 1);
    } else if (event.key === "ArrowRight") {
      focus(at + 1);
    }
  };
  return (
    <fieldset data-name="six-digits" className="flex flex-col gap-1.5">
      <legend className="mb-1.5 text-note font-semibold">The six digits</legend>
      <div ref={row} className="flex gap-1.5">
        {BOXES.map((at) => (
          <input
            key={at}
            type="text"
            inputMode="numeric"
            autoComplete="off"
            aria-label={`Digit ${at + 1} of 6`}
            aria-invalid={isWrong}
            data-motion="digit-right"
            data-right={isRight || undefined}
            // One stop for the Tab key: the next box that's empty.
            tabIndex={at === Math.min(typed.length, 5) ? 0 : -1}
            value={typed.charAt(at)}
            onPaste={onPaste}
            onKeyDown={onKeyDown(at)}
            onFocus={(event) => event.target.select()}
            onChange={(event) => {
              const digits = event.target.value.replace(/\D/g, "");
              if (digits.length > 2) {
                // All of them at once, as a password manager fills them in.
                put(0, digits.slice(-6));
              } else if (digits !== "") {
                // The box held one already: what's new is the last.
                put(Math.min(at, typed.length), digits.slice(-1));
              }
            }}
            className="h-11 w-10 rounded-lg border border-input bg-field text-center font-mono text-lg data-right:border-success aria-invalid:border-destructive"
          />
        ))}
      </div>
      <p aria-live="polite" className="min-h-5 text-note tone-destructive tone-word">
        {isWrong ? "That isn't the code. Wait for the next six digits and type those." : null}
      </p>
    </fieldset>
  );
}

const SIDE = 25;
const CELLS = Array.from({ length: SIDE * SIDE }, (_, at) => at);

/** Whether the cell `x`, `y` is dark: the three corner marks, and a pattern that means nothing. */
function isDark(x: number, y: number, picture: number): boolean {
  for (const [left, top] of [
    [0, 0],
    [SIDE - 7, 0],
    [0, SIDE - 7],
  ] as const) {
    const [dx, dy] = [x - left, y - top];
    if (dx >= -1 && dx <= 7 && dy >= -1 && dy <= 7) {
      const ring = Math.max(Math.abs(dx - 3), Math.abs(dy - 3));
      return ring === 3 || ring <= 1;
    }
  }
  return ((x * 7 + y * 13 + x * y * (2 + picture)) ^ (x * 5 + y)) % 5 < 2;
}

/** Looks like a code for a phone's camera, and is none. Dark on light in both themes, as those have to be. */
function FakeQr({ picture }: { picture: number }) {
  return (
    <svg
      data-name="qr-code"
      role="img"
      aria-label="The picture to scan with an authenticator app"
      viewBox={`-2 -2 ${SIDE + 4} ${SIDE + 4}`}
      shapeRendering="crispEdges"
      className="size-36 shrink-0 rounded-lg bg-scan-ground fill-scan-ink"
    >
      {CELLS.map((at) => {
        const [x, y] = [at % SIDE, Math.floor(at / SIDE)];
        return isDark(x, y, picture) ? <rect key={at} x={x} y={y} width="1" height="1" /> : null;
      })}
    </svg>
  );
}

const LETTERS = "abcdefghijklmnopqrstuvwxyz234567";

/** Which made-up codes: the first ones, and the ones that take their place. */
const SEEDS = { first: 2_468, again: 9_753 } as const;

/** Ten codes of 20 letters, the same every time: made up, and shaped as the server's are. */
function fakeCodes(which: keyof typeof SEEDS): readonly string[] {
  let state: number = SEEDS[which];
  const next = () => {
    state = (state * 1_103 + 12_345) % 65_536;
    // Its last bits go round in a small circle; the ones above them don't.
    return LETTERS.charAt(Math.floor(state / 256) % LETTERS.length);
  };
  return Array.from({ length: 10 }, () =>
    Array.from({ length: 5 }, () => Array.from({ length: 4 }, next).join("")).join("-"),
  );
}

/** Shown once: the way in without the phone. `which`: the first ones, or new ones in their place. */
export function RecoveryCodes({
  which = "first",
  next,
  onDone,
}: {
  which?: keyof typeof SEEDS;
  next: string;
  onDone: () => void;
}) {
  const codes = useMemo(() => fakeCodes(which), [which]);
  const [saved, setSaved] = useState(false);
  const list = useRef<HTMLOListElement>(null);
  useLayoutEffect(() => {
    if (saved) {
      arriveInOrder(list.current?.querySelectorAll("[data-motion=code-saved]") ?? [], {
        what: "pip",
      });
    }
  }, [saved]);
  return (
    <>
      <StepHead
        title={which === "first" ? "Save your recovery codes" : "Save your new recovery codes"}
        line={`${which === "first" ? "" : "The ones before don't count any more. "}Without your phone, each of them signs you in once. They're shown only now. Keep them in a password manager, or on paper, and not only on the phone they stand in for.`}
      />
      <ol
        ref={list}
        data-name="recovery-codes"
        className="grid gap-x-2 gap-y-1 surface-quiet px-2 py-3 font-mono text-note select-text @min-[34rem]/page:grid-cols-2"
      >
        {codes.map((code) => (
          <li key={code} className="flex items-center gap-1 whitespace-nowrap">
            {code}
            {/* Its tick has its place from the start: nothing moves when it comes. */}
            <span className="inline-flex size-3.5 shrink-0 text-success select-none">
              {saved ? (
                <span data-motion="code-saved" className="inline-flex">
                  <CheckIcon aria-hidden className="size-3.5" />
                </span>
              ) : null}
            </span>
          </li>
        ))}
      </ol>
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <CopyOut name="copy-recovery" label="Copy" text={codes.join("\n")} shown />
        <Tick name="saved-them" on={saved} onChange={setSaved}>
          I've saved them
        </Tick>
      </div>
      <Button
        data-name="codes-done"
        size="lg"
        disabled={!saved}
        className="mt-auto w-full"
        onClick={onDone}
      >
        <Become as={saved ? "saved" : "first"}>{saved ? next : "Save them first"}</Become>
      </Button>
    </>
  );
}
