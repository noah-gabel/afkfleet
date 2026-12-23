// The first run, a stub in six steps with nothing to fill in: D6 designs it. Two answers are kept,
// where the bots play and the edition, since what comes after them reads differently.
import { useState } from "react";
import { useActivity } from "../activity";
import { Logo, Wordmark } from "../Brand";
import { ServerMark } from "../icons";
import { Button, ChoiceCard } from "../ui";
import type { Edition, ServerId } from "../world/types";
import { useWorld } from "../world/world";
import { EditionChoice } from "./LinkAccount";

const STEPS = [
  { title: "Welcome", line: "Your bots play Minecraft while you're away. This takes two minutes." },
  { title: "Connect", line: "Your friend's invite leads here: https://fleet.example.com" },
  { title: "Sign in with 2FA", line: "A name, a password, and a code from your phone each time." },
  { title: "Where do your bots play?", line: "This decides which jobs and values you see first." },
  { title: "Link an account", line: "Each bot needs a Minecraft account of its own. Which one?" },
  { title: "Ready", line: "Next, link the account inside the app, and start your first bot." },
] as const;

export function FirstRun() {
  const { act } = useWorld();
  const [step, setStep] = useState(0);
  const [server, setServer] = useState<ServerId>("hugo");
  const [edition, setEdition] = useState<Edition>("java");
  const { title, line } = STEPS[step] ?? STEPS[0];
  // D1's words for it are "jobs" and "quick actions", which only one of D3's options has.
  const inD1 = useActivity() === null;
  const last = step === STEPS.length - 1;
  return (
    <main className="flex h-full flex-col items-center overflow-y-auto p-6">
      <div className="m-auto flex min-h-96 w-full max-w-md flex-col gap-5 rounded-lg border bg-card p-6">
        <div className="flex items-center gap-2 text-base tracking-tight">
          <Logo />
          <Wordmark />
          <span className="ml-auto font-mono text-xs text-muted-foreground">
            Step {step + 1} of {STEPS.length}
          </span>
        </div>
        <div aria-hidden="true" className="flex gap-1">
          {STEPS.map((one, index) => (
            <span
              key={one.title}
              className={`h-1 flex-1 rounded-full ${index <= step ? "bg-primary" : "bg-muted"}`}
            />
          ))}
        </div>
        <div aria-live="polite" className="flex flex-col gap-1.5">
          <h1 className="text-xl font-semibold tracking-tight">{title}</h1>
          <p className="text-muted-foreground">
            {step === 3 && !inD1 ? "This decides what your bots can do there." : line}
          </p>
        </div>
        {step === 3 ? (
          <div className="flex flex-col gap-2">
            <ChoiceCard
              title="HugoSMP"
              about="Everything is set up for it"
              chosen={server === "hugo"}
              onChoose={() => setServer("hugo")}
            >
              <ServerMark id="hugo" />
            </ChoiceCard>
            <ChoiceCard
              title="Another server"
              about={
                inD1
                  ? "Works too, without balance and quick actions"
                  : "Works too, without selling, payouts and the auction"
              }
              chosen={server === "example"}
              onChoose={() => setServer("example")}
            >
              <ServerMark id="example" />
            </ChoiceCard>
          </div>
        ) : null}
        {step === 4 ? <EditionChoice value={edition} onChange={setEdition} /> : null}
        <div className="mt-auto flex gap-2">
          {step === 0 ? null : (
            <Button variant="outline" size="lg" onClick={() => setStep(step - 1)}>
              Back
            </Button>
          )}
          <Button
            size="lg"
            className="flex-1"
            onClick={() => {
              if (last) {
                act({ type: "first-run", server, edition });
              } else {
                setStep(step + 1);
              }
            }}
          >
            {last ? "Open the app" : "Next"}
          </Button>
        </div>
      </div>
    </main>
  );
}
