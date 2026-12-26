// A fleet with a certificate of its own (D6): the file is chosen, and its fingerprint compared with the one the
// invitation names, or by the person where it names none. Nothing connects before that's settled.
import { CircleCheckIcon, FileIcon, TriangleAlertIcon } from "lucide-react";
import { Button } from "../shared/ui";
import { Tick } from "./Tick";

/** Whether the fleet's own certificate is settled, or what's missing for that. */
export type CertificateIs = "none" | "wanted" | "uncompared" | "other" | "same";

/** Whose server it is: the Owner's own, somebody else's, or either where the app can't know. */
export type Whose = "own" | "theirs" | "either";

const CHOOSE: Readonly<Record<Whose, string>> = {
  own: "Choose the CA file from your server. afkfleet then trusts this server by it.",
  theirs: "Only choose a file your admin gave you. afkfleet then trusts this server by it.",
  either:
    "Only choose a file your admin gave you, or the one from your own server. afkfleet then trusts this server by it.",
};
const COMPARED: Readonly<Record<Whose, string>> = {
  own: "It's the same as on my server",
  theirs: "I've compared it with my admin's, and it's the same",
  either: "I've compared it with my admin's or my server's, and it's the same",
};

/** For a server with a certificate of its own: once it's asked for, or where the invitation says so. */
export function Certificate({
  is,
  of,
  inInvitation,
  whose,
  compared,
  onCompared,
  onChoose,
}: {
  is: CertificateIs;
  /** The chosen file's fingerprint; null while there's none. */
  of: string | null;
  inInvitation: readonly string[];
  whose: Whose;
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
      <p>{CHOOSE[whose]}</p>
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
              {COMPARED[whose]}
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
