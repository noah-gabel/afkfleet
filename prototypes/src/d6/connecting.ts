// Connecting to a fleet (D6): what has to be settled before anything is sent, the waiting for its answer, and
// what comes in the place of one: nobody answers, or this PC doesn't trust the server's certificate.
import { useEffect, useState } from "react";
import type { Found } from "../shared/world/found";
import {
  type CertificateFile,
  fingerprintsOf,
  isSilent,
  isTrusted,
} from "../shared/world/invitation";
import type { Door } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import type { CertificateIs } from "./Certificate";

/** How long the fake server takes to answer, and until nobody waits for one that doesn't, in ms. */
export const ANSWERS = 900;
const GIVES_UP = 3_500;

/**
 * What the certificates of the chosen file are to the ones the invitation names (D6-24). They're the same only
 * as a whole: a file with one more in it would have that one trusted too.
 */
function compared(file: CertificateFile, invitation: readonly string[]): "same" | "more" | "other" {
  const inFile = fingerprintsOf(file);
  if (!invitation.every((one) => inFile.includes(one))) {
    return "other";
  }
  return inFile.every((one) => invitation.includes(one)) ? "same" : "more";
}

/** `toLogIn`: whoever connects has a sign-in there, or has no code to make one. */
export function useConnecting(door: Door, found: Found, toLogIn: boolean) {
  const { act } = useWorld();
  const { address, fingerprints } = found;
  const { file } = door;
  const [isBusy, setBusy] = useState(false);
  /** The address nobody answered at, and the one whose certificate isn't trusted. */
  const [silentAt, setSilentAt] = useState<string | null>(null);
  const [untrustedAt, setUntrustedAt] = useState<string | null>(null);
  /** The address the person says a certificate file belongs to. */
  const [askedAt, setAskedAt] = useState<string | null>(null);
  /** The file whose fingerprints the person has compared by hand, and the one that came as text. */
  const [accepted, setAccepted] = useState<CertificateFile | null>(null);
  const [pasted, setPasted] = useState<CertificateFile | null>(null);
  const isAt = (one: string | null) => address !== null && one === address;
  const certificate: CertificateIs =
    file === null
      ? fingerprints.length > 0 || isAt(askedAt) || isAt(untrustedAt)
        ? "wanted"
        : "none"
      : fingerprints.length > 0
        ? compared(file, fingerprints)
        : accepted === file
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
        } else if (!isTrusted(address, file)) {
          // By the file that was chosen it isn't trusted either: that one isn't this server's.
          setUntrustedAt(address);
          setAccepted(null);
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
  }, [isBusy, address, file, toLogIn, act]);
  const isReady = address !== null && (certificate === "none" || certificate === "same");
  const choose = (next: CertificateFile | null) =>
    act({ type: "setup", step: { do: "door", change: { file: next } } });
  return {
    isBusy,
    isReady,
    /** Nobody answers at the address that stands there now. */
    isSilent: isAt(silentAt),
    /** Somebody does, with a certificate this PC doesn't trust, and nothing was done about that yet. */
    isUntrusted: isAt(untrustedAt) && certificate !== "same",
    certificate,
    /** The chosen certificate came as text, not as a file. */
    isPasted: file !== null && pasted === file,
    accept: () => setAccepted(file),
    connect: () => {
      if (isReady && !isBusy) {
        setBusy(true);
      }
    },
    cancel: () => setBusy(false),
    /** "My admin sent a certificate file", there and back. */
    askForFile: () => {
      setAskedAt(isAt(askedAt) ? null : address);
      choose(null);
    },
    /** The wrong ones come from the prototype's bar; choosing again is the fleet's own. */
    chooseFile: () => {
      setAccepted(null);
      setPasted(null);
      choose(file === "same" ? null : "same");
    },
    pasteText: () => {
      setAccepted(null);
      setPasted("same");
      choose("same");
    },
  };
}
