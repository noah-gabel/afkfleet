// Linking a Minecraft account, a fake in two steps: Java or Bedrock, then a code to enter at
// Microsoft. Signing an account in again is the second step alone.
import { CopyIcon } from "lucide-react";
import { useState } from "react";
import { NOT_HERE, useAppWindow } from "../../frame/window";
import { useAddLabel } from "../activity";
import { Sheet } from "../Sheet";
import { Button, ChoiceCard } from "../ui";
import { nextName } from "../world/seed";
import type { Edition } from "../world/types";
import { useWorld } from "../world/world";

const EDITIONS: readonly { value: Edition; title: string; about: string }[] = [
  { value: "java", title: "Java", about: "Minecraft: Java Edition on a PC" },
  { value: "bedrock", title: "Bedrock", about: "Minecraft on a phone, a console or Windows" },
];

/** Java or Bedrock. */
export function EditionChoice({
  value,
  onChange,
}: {
  value: Edition;
  onChange: (edition: Edition) => void;
}) {
  return (
    <div className="flex flex-col gap-2">
      {EDITIONS.map((one) => (
        <ChoiceCard
          key={one.value}
          title={one.title}
          about={one.about}
          chosen={one.value === value}
          onChoose={() => onChange(one.value)}
        />
      ))}
    </div>
  );
}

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
  const [edition, setEdition] = useState<Edition>(world.edition);
  const [step, setStep] = useState<1 | 2>(1);
  const name = nextName(world);
  const addBot = useAddLabel();
  return (
    <Sheet title={addBot} mark={`Step ${step} of 2`} onClose={onClose}>
      {step === 1 ? (
        <>
          <p className="text-muted-foreground">Which Minecraft does the account have?</p>
          <EditionChoice value={edition} onChange={setEdition} />
          <Button onClick={() => setStep(2)}>Next</Button>
        </>
      ) : (
        <>
          <MicrosoftCode />
          <div className="flex gap-2">
            <Button variant="outline" onClick={() => setStep(1)}>
              Back
            </Button>
            <Button
              className="flex-1"
              onClick={() => {
                act({ type: "link", edition });
                note(`${name} is linked. Its bot is ready to start.`);
                onClose();
                onLinked(name);
              }}
            >
              Done
            </Button>
          </div>
        </>
      )}
    </Sheet>
  );
}

/** The sheet that signs `account` in again. */
export function SignInAgain({ account, onClose }: { account: string; onClose: () => void }) {
  const { act } = useWorld();
  const { note } = useAppWindow();
  return (
    <Sheet title={`Sign ${account} in again`} onClose={onClose}>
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
      <div className="flex items-center justify-between gap-2 rounded-lg border bg-card p-3">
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
