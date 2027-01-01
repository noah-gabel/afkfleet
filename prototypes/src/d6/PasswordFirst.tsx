// A sheet that asks for the password before it does anything (D6-26): whoever sits down at an unlocked PC
// changes nothing about the sign-in. It may show a secret, so it's gone at once when it's closed (D2-7).
import { type FormEvent, type ReactNode, useEffect, useState } from "react";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button } from "../shared/ui";
import { ANSWERS } from "./connecting";
import { PasswordField } from "./PasswordField";

/** The one password the prototype refuses. */
const WRONG = "wrong";

export function PasswordFirst({
  name,
  title,
  why,
  goesOn,
  onClose,
  children,
}: {
  name: string;
  title: string;
  /** Why it's asked for, in one sentence. */
  why: string;
  /** The button's words. */
  goesOn: string;
  onClose: () => void;
  /** What comes once it was right. */
  children: ReactNode;
}) {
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
    return children;
  }
  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    if (typed !== "" && phase !== "busy") {
      setPhase("busy");
    }
  };
  return (
    <Sheet
      name={name}
      title={title}
      secret
      onClose={onClose}
      footer={
        <>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button
            data-name="password-done"
            className="flex-1"
            disabled={typed === ""}
            aria-disabled={phase === "busy"}
            onClick={() => submit()}
          >
            {phase === "busy" ? "Asking the server…" : goesOn}
          </Button>
        </>
      }
    >
      <StepHead title="Type your password first" line={why} />
      <form onSubmit={submit}>
        <PasswordField
          name="password-first"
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
