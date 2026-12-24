// The first run, a stub in five steps with nothing to fill in: D6 designs it. One answer is kept, where
// the bots play, since what comes after it reads differently.
import { useState } from "react";
import { useActivity } from "../activity";
import { Logo, Wordmark } from "../Brand";
import { ServerMark } from "../icons";
import { Button, ChoiceCard } from "../ui";
import type { ServerId } from "../world/types";
import { useWorld } from "../world/world";

const STEPS = [
  { title: "Welcome", line: "Your bots play Minecraft while you're away. This takes two minutes." },
  { title: "Connect", line: "Your friend's invite leads here: https://fleet.example.com" },
  { title: "Sign in with 2FA", line: "A name, a password, and a code from your phone each time." },
  { title: "Where do your bots play?", line: "This decides which jobs and values you see first." },
  { title: "Ready", line: "Next, link a Minecraft account for your first bot, and start it." },
] as const;

export function FirstRun() {
  const { act } = useWorld();
  const [step, setStep] = useState(0);
  const [server, setServer] = useState<ServerId>("hugo");
  const { title, line } = STEPS[step] ?? STEPS[0];
  // D1's words for it are "jobs" and "quick actions", which only one of D3's options has.
  const activity = useActivity();
  const inD1 = activity === null;
  const Introduce = activity?.presets?.Introduce;
  const [introducing, setIntroducing] = useState(false);
  const last = step === STEPS.length - 1;
  if (introducing && Introduce !== undefined) {
    const done = () => {
      setIntroducing(false);
      setStep(step + 1);
    };
    return (
      <main className="flex h-full flex-col items-center overflow-y-auto p-6">
        <div
          data-name="first-run"
          className="m-auto flex min-h-96 w-full max-w-md flex-col gap-4 surface-card p-6"
        >
          <Introduce server={server} onDone={done} />
        </div>
      </main>
    );
  }
  return (
    <main className="flex h-full flex-col items-center overflow-y-auto p-6">
      <div
        data-name="first-run"
        className="m-auto flex min-h-96 w-full max-w-md flex-col gap-5 surface-card p-6"
      >
        <div className="flex items-center gap-2 text-base tracking-tight">
          <Logo />
          <Wordmark />
          <span className="ml-auto font-mono text-xs text-muted-foreground">
            Step {step + 1} of {STEPS.length}
          </span>
        </div>
        <div data-name="first-run-steps" aria-hidden="true" className="flex gap-1">
          {STEPS.map((one, index) => (
            <span
              key={one.title}
              className={`h-1 flex-1 rounded-full ${index <= step ? "bg-primary" : "bg-muted"}`}
            />
          ))}
        </div>
        <div aria-live="polite" className="flex flex-col gap-1.5">
          <h1 className="type-hero">{title}</h1>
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
                act({ type: "first-run", server });
              } else if (step === 3 && server === "hugo" && Introduce !== undefined) {
                setIntroducing(true);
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
