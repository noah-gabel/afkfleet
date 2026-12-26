// Connecting to a fleet (D6): what has to be settled before anything is sent, the waiting for its answer, and
// that nobody answers. Both kinds of first screens go by it.
import { useEffect, useState } from "react";
import type { Found } from "../shared/world/found";
import { fingerprintOf, isSilent } from "../shared/world/invitation";
import type { Door } from "../shared/world/setup";
import { useWorld } from "../shared/world/world";
import type { CertificateIs } from "./Certificate";

/** How long the fake server takes to answer, and until nobody waits for one that doesn't, in ms. */
export const ANSWERS = 900;
const GIVES_UP = 3_500;

/** `toLogIn`: whoever connects has a sign-in there, or has no code to make one. */
export function useConnecting(door: Door, found: Found, toLogIn: boolean) {
  const { act } = useWorld();
  const { address, fingerprints } = found;
  const [isBusy, setBusy] = useState(false);
  /** The address nobody answered at. */
  const [silentAt, setSilentAt] = useState<string | null>(null);
  const [compared, setCompared] = useState(false);
  const [hasFile, setHasFile] = useState(false);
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
  const isReady = address !== null && (certificate === "none" || certificate === "same");
  return {
    isBusy,
    isReady,
    /** Nobody answers at the address that stands there now. */
    isSilent: address !== null && silentAt === address,
    certificate,
    compared,
    setCompared,
    connect: () => {
      if (isReady && !isBusy) {
        setBusy(true);
      }
    },
    cancel: () => setBusy(false),
    /** "My admin sent a certificate file", there and back. */
    askForFile: () => {
      setHasFile(!hasFile);
      act({ type: "setup", step: { do: "door", change: { file: null } } });
    },
    chooseFile: () => {
      setCompared(false);
      // The wrong one comes from the prototype's bar; choosing again is the fleet's own.
      act({
        type: "setup",
        step: { do: "door", change: { file: door.file === "same" ? null : "same" } },
      });
    },
  };
}
