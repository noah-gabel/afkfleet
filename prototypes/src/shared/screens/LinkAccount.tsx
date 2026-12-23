// Linking a Minecraft account, a fake: a code to enter at Microsoft. Signing an account in again is the
// same step. The code is a secret: its sheet closes at once and leaves nothing on the page.
import { CopyIcon } from "lucide-react";
import { useState } from "react";
import { NOT_HERE, useAppWindow } from "../../frame/window";
import { useAddLabel } from "../activity";
import { Sheet } from "../Sheet";
import { Button } from "../ui";
import { nextName } from "../world/seed";
import { useWorld } from "../world/world";

/** The sheet that links an account. `onLinked` gets the new bot's name. */
export function LinkAccount({
  onClose,
  onLinked,
}: {
  onClose: () => void;
  onLinked: (bot: string) => void;
}) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const name = nextName(world);
  const addBot = useAddLabel();
  return (
    <Sheet name="link-account" title={addBot} secret onClose={onClose}>
      <MicrosoftCode />
      <Button
        onClick={() => {
          act({ type: "link" });
          note(`${name} is linked. Its bot is ready to start.`);
          onClose();
          onLinked(name);
        }}
      >
        Done
      </Button>
    </Sheet>
  );
}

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
