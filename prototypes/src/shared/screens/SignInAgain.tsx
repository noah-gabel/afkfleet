// Signing an account in again: the same page at Microsoft as when it was added (D6). The code is a secret: its sheet
// closes at once and leaves nothing on the page.
import { useEffect, useRef } from "react";
import { MicrosoftCode, WaitsForMicrosoft } from "../../d6/Linking";
import { useAppWindow } from "../../frame/window";
import { Sheet } from "../Sheet";
import { Button } from "../ui";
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
