// New recovery codes (D6-22), for whoever closed afkfleet on the page that showed the first ones: those can't
// be shown again. They sign somebody in without the phone, so the password is asked for before there are any
// (D6-26): whoever sits down at an unlocked PC gets none. Closed before they're saved, the start card goes on
// saying that there are none. It shows a secret, so the sheet is gone at once when it's closed (D2-7).
import { type FormEvent, useEffect, useState } from "react";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button } from "../shared/ui";
import { useWorld } from "../shared/world/world";
import { ANSWERS } from "./connecting";
import { PasswordField } from "./PasswordField";
import { RecoveryCodes } from "./TwoFactor";

/** The one password the prototype refuses. */
const WRONG = "wrong";

export function NewCodes({ onClose }: { onClose: () => void }) {
  const { act } = useWorld();
  const [typed, setTyped] = useState("");
  const [shown, setShown] = useState(false);
  const [phase, setPhase] = useState<"idle" | "busy" | "wrong" | "right">("idle");
  const isWrong = typed === WRONG;
  useEffect(() => {
    if (phase !== "busy") {
      return;
    }
    const timer = window.setTimeout(() => setPhase(isWrong ? "wrong" : "right"), ANSWERS);
    return () => window.clearTimeout(timer);
  }, [phase, isWrong]);
  if (phase === "right") {
    return (
      <Sheet name="new-codes" title="Recovery codes" secret onClose={onClose}>
        <RecoveryCodes
          which="again"
          next="Done"
          onDone={() => {
            act({ type: "setup", step: { do: "codes-saved" } });
            onClose();
          }}
        />
      </Sheet>
    );
  }
  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    if (typed !== "" && phase !== "busy") {
      setPhase("busy");
    }
  };
  return (
    <Sheet
      name="new-codes"
      title="Recovery codes"
      secret
      onClose={onClose}
      footer={
        <>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button
            data-name="codes-password-done"
            className="flex-1"
            disabled={typed === ""}
            aria-disabled={phase === "busy"}
            onClick={() => submit()}
          >
            {phase === "busy" ? "Asking the server…" : "Make new codes"}
          </Button>
        </>
      }
    >
      <StepHead
        title="Type your password first"
        line="Each code signs you in without your phone, so nobody else at this PC may make them."
      />
      <form onSubmit={submit}>
        <PasswordField
          name="codes-password"
          label="Your afkfleet password"
          problem={phase === "wrong" ? "That isn't your password." : null}
          shown={shown}
          onShow={() => setShown(!shown)}
          value={typed}
          onChange={(value) => {
            setTyped(value);
            setPhase("idle");
          }}
          isFirst
        />
        <button type="submit" hidden aria-hidden tabIndex={-1} />
      </form>
    </Sheet>
  );
}
