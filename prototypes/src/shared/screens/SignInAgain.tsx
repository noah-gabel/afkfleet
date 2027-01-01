// Signing an account in again: the same page at Microsoft as when it was added (D6). The code is a secret: its sheet
// closes at once and leaves nothing on the page.
import { useEffect, useRef } from "react";
import { LinkEnded, MicrosoftCode, WaitsForMicrosoft } from "../../d6/Linking";
import { useAppWindow } from "../../frame/window";
import { Sheet } from "../Sheet";
import { Button } from "../ui";
import { triesLeft } from "../world/setup";
import { useWorld } from "../world/world";

/** The sheet that signs `account` in again. It goes by itself once that's done. */
export function SignInAgain({ account, onClose }: { account: string; onClose: () => void }) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const asked = world.setup?.again ?? null;
  const wasAsked = useRef(false);
  useEffect(() => {
    act({ type: "setup", step: { do: "code", shown: true, again: account } });
    return () => act({ type: "setup", step: { do: "code", shown: false } });
  }, [act, account]);
  useEffect(() => {
    if (asked === account) {
      wasAsked.current = true;
    } else if (wasAsked.current) {
      note(`${account} is signed in again.`);
      onClose();
    }
  }, [asked, account, note, onClose]);
  const end = world.setup?.linkEnd ?? null;
  if (end !== null && world.setup?.codeSince == null) {
    return (
      <Sheet
        name="sign-in-again"
        title={`Sign ${account} in again`}
        onClose={onClose}
        footer={
          <>
            <Button variant="outline" onClick={onClose}>
              Close
            </Button>
            {triesLeft(world) > 0 ? (
              <Button
                data-name="get-code"
                className="flex-1"
                onClick={() =>
                  act({ type: "setup", step: { do: "code", shown: true, again: account } })
                }
              >
                Get a new code
              </Button>
            ) : null}
          </>
        }
      >
        <LinkEnded end={end} onAccounts={onClose} />
      </Sheet>
    );
  }
  return (
    <Sheet
      name="sign-in-again"
      title={`Sign ${account} in again`}
      secret
      onClose={onClose}
      footer={
        <>
          <Button data-name="cancel" variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <WaitsForMicrosoft />
        </>
      }
    >
      <MicrosoftCode again={account} />
    </Sheet>
  );
}
