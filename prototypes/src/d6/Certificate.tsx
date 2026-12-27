// A fleet with a certificate of its own (D6): the file is chosen, or its text pasted, and every fingerprint in
// it is compared with the ones the invitation names, or by the person where it names none. Nothing connects
// before that's settled.
import { CircleCheckIcon, FileIcon, TriangleAlertIcon } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { Button, cx } from "../shared/ui";

/**
 * Whether the fleet's own certificate is settled, or what's missing for that. `more`: the file has every one the
 * invitation names, and one it doesn't.
 */
export type CertificateIs = "none" | "wanted" | "uncompared" | "other" | "more" | "same";

/** Whose server it is: somebody else's, or theirs or the person's own where the app can't know. */
type Whose = "theirs" | "either";

const CHOOSE: Readonly<Record<Whose, string>> = {
  theirs: "Only choose a file your admin gave you. afkfleet then trusts this server by it.",
  either:
    "Only choose a file your admin gave you, or the one from your own server. afkfleet then trusts this server by it.",
};

/** What a certificate's text begins with. */
const BEGINS = "-----BEGIN CERTIFICATE-----";

/** For a server with a certificate of its own: once it's asked for, or where the invitation says so. */
export function Certificate({
  is,
  of,
  inInvitation,
  whose,
  isPasted,
  onAccept,
  onChoose,
  onPaste,
}: {
  is: CertificateIs;
  /** The fingerprints of the chosen file; null while there's none. */
  of: readonly string[] | null;
  inInvitation: readonly string[];
  whose: Whose;
  /** It came as text, not as a file. */
  isPasted: boolean;
  /** The person has compared the fingerprints, where the invitation names none. */
  onAccept: () => void;
  onChoose: () => void;
  onPaste: () => void;
}) {
  const isTold = inInvitation.length > 0;
  const [asText, setAsText] = useState(false);
  if (is === "none") {
    return null;
  }
  return (
    <div data-name="certificate" className="flex flex-col items-start gap-2 surface-quiet p-3">
      {isTold ? <p className="font-semibold">This server has a certificate of its own</p> : null}
      <p>{CHOOSE[whose]}</p>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <Button
          data-name="choose-certificate"
          variant="outline"
          size="sm"
          aria-label={of === null || isPasted ? undefined : "fleet-ca.crt: choose another file"}
          onClick={() => {
            setAsText(false);
            onChoose();
          }}
        >
          <FileIcon aria-hidden />
          {of === null || isPasted ? "Choose the certificate file" : "fleet-ca.crt"}
        </Button>
        <Button
          data-name="paste-certificate"
          variant="link"
          size="sm"
          className="px-0!"
          aria-expanded={asText}
          onClick={() => setAsText(!asText)}
        >
          {isPasted ? "Pasted as text" : "Paste it as text"}
        </Button>
      </div>
      {asText ? (
        <AsText
          onRight={() => {
            setAsText(false);
            onPaste();
          }}
        />
      ) : null}
      {of === null ? null : (
        <>
          <dl data-name="fingerprints" className="flex w-full flex-col gap-2">
            <Fingerprints
              name="The file's fingerprints"
              of={of}
              unnamed={isTold ? (one) => !inInvitation.includes(one) : undefined}
            />
            {isTold ? (
              <Fingerprints name="The invitation's fingerprints" of={inInvitation} />
            ) : null}
          </dl>
          {isTold ? (
            <Compared isRight={is === "same"}>
              {is === "same"
                ? "They're the same."
                : is === "more"
                  ? "This file holds a certificate the invitation doesn't name. Don't use it. Ask who sent it, another way than this message."
                  : "They're not the same. Don't use this file. Ask who sent it, another way than this message."}
            </Compared>
          ) : is === "same" ? (
            <Compared isRight>You compared them. afkfleet trusts this server by them.</Compared>
          ) : (
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
              <p className="font-semibold">Compare them with what your admin sent you.</p>
              <Button data-name="compared-fingerprint" size="sm" onClick={onAccept}>
                They're the same
              </Button>
            </div>
          )}
        </>
      )}
    </div>
  );
}

/** What came of comparing them. */
const Compared = ({ isRight, children }: { isRight: boolean; children: ReactNode }) => (
  <p
    data-name="fingerprints-compared"
    aria-live="polite"
    className="flex items-start gap-2 font-semibold"
  >
    {isRight ? (
      <CircleCheckIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-success" />
    ) : (
      <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
    )}
    <span>{children}</span>
  </p>
);

/** The certificate as text, for whoever got it in a message and not as a file. */
function AsText({ onRight }: { onRight: () => void }) {
  const [text, setText] = useState("");
  const field = useRef<HTMLTextAreaElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const isWrong = text.trim() !== "";
  useEffect(() => field.current?.focus({ preventScroll: true }), []);
  // In a small window the field, and what's wrong with it, come under the page's edge.
  useEffect(() => {
    box.current?.scrollIntoView({ block: isWrong ? "end" : "nearest" });
  }, [isWrong]);
  return (
    <div ref={box} className="w-full scroll-mb-3">
      <Field
        name="certificate-text"
        label="The certificate's text"
        problem={isWrong ? `That's no certificate. It begins with ${BEGINS}.` : null}
      >
        {({ id, describedBy, invalid }) => (
          <textarea
            ref={field}
            id={id}
            rows={2}
            spellCheck={false}
            autoComplete="off"
            placeholder={BEGINS}
            aria-describedby={describedBy}
            aria-invalid={invalid}
            // The Tab key brings only its first line into sight, and the outline needs room under it.
            onFocus={() => box.current?.scrollIntoView({ block: "nearest" })}
            value={text}
            onChange={(event) => {
              const typed = event.target.value;
              setText(typed);
              if (typed.trim().startsWith(BEGINS)) {
                onRight();
              }
            }}
            className={cx(INPUT, "h-auto w-full resize-none py-2 font-mono text-note")}
          />
        )}
      </Field>
    </div>
  );
}

function Fingerprints({
  name,
  of,
  unnamed,
}: {
  name: string;
  of: readonly string[];
  /** Whether the invitation doesn't name one of them. */
  unnamed?: ((one: string) => boolean) | undefined;
}) {
  return (
    <div className="flex flex-col">
      <dt className="text-note text-muted-foreground">{name}</dt>
      {of.map((one) => (
        <dd key={one} data-name="fingerprint" className="font-mono text-note break-all select-text">
          {one}
          {unnamed?.(one) === true ? (
            <span className="font-sans font-semibold break-normal"> (not in the invitation)</span>
          ) : null}
        </dd>
      ))}
    </div>
  );
}
