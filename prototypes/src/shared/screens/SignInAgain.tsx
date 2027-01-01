// Signing an account in again, a fake: a code to enter at Microsoft. The code is a secret: its sheet closes at
// once and leaves nothing on the page.
import { CopyIcon } from "lucide-react";
import { useState } from "react";
import { NOT_HERE, useAppWindow } from "../../frame/window";
import { Sheet } from "../Sheet";
import { Button } from "../ui";
import { useWorld } from "../world/world";

/** The sheet that signs `account` in again. */
export function SignInAgain({ account, onClose }: { account: string; onClose: () => void }) {
  const { act } = useWorld();
  const { note } = useAppWindow();
  return (
    <Sheet name="sign-in-again" title={`Sign ${account} in again`} secret onClose={onClose}>
      <MicrosoftCode />
      <Button
        onClick={() => {
          act({ type: "sign-in-again", account });
          note(`${account} is signed in again.`);
          onClose();
        }}
      >
        Done
      </Button>
    </Sheet>
  );
}

const CODE = "DEMO-2468";

function MicrosoftCode() {
  const { note } = useAppWindow();
  const [copied, setCopied] = useState(false);
  return (
    <>
      <p className="text-muted-foreground">
        Enter this code at Microsoft and sign in with the bot's account. The password stays with
        Microsoft.
      </p>
      <div
        data-name="microsoft-code"
        className="flex items-center justify-between gap-2 surface-card pad-card"
      >
        <span className="font-mono text-xl font-semibold tracking-widest">{CODE}</span>
        <Button variant="outline" size="sm" onClick={() => setCopied(true)}>
          <CopyIcon aria-hidden />
          {copied ? "Copied" : "Copy"}
        </Button>
      </div>
      <Button variant="outline" onClick={() => note(`It would open Microsoft's page. ${NOT_HERE}`)}>
        Open Microsoft's page
      </Button>
    </>
  );
}
