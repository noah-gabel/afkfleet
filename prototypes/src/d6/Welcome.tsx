// Option E (D6): the way from the guide into the app, and the greeting it ends with.
import { type ReactNode, useState } from "react";
import { useWorld } from "../shared/world/world";
import { NextCard } from "./NextCard";

/** The app behind the guide. */
export function Welcome({ children }: { children: ReactNode }) {
  return (
    <div data-name="main-window" className="relative isolate h-full">
      {children}
    </div>
  );
}

/** What the overview opens with: the greeting, for the one visit the guide led to, and the start card. */
export function StartHome() {
  const { world } = useWorld();
  const welcome = world.setup?.welcome;
  const [isShown] = useState(welcome === "plays");
  return (
    <>
      {isShown && welcome !== "over" ? <Greeting /> : null}
      <NextCard />
    </>
  );
}

function Greeting() {
  const { world } = useWorld();
  const { me, setup } = world;
  const hasBots = world.bots.length > 0;
  const [wasBack] = useState(hasBots);
  const isLeft = (setup?.guide.later.length ?? 0) > 0;
  return (
    <div data-name="greeting" className="flex flex-col gap-0.5">
      <h2 tabIndex={-1} className="type-hero outline-none">
        {wasBack ? "Welcome back" : "Welcome"}, {me}
      </h2>
      <p className="text-muted-foreground">
        {wasBack ? "Your bots are where you left them." : "This is where your bots live."}
        {isLeft ? " What you left for later is under Profile, “This PC”." : null}
        {setup?.hasRead === false ? " How your account is handled is under Accounts." : null}
      </p>
    </div>
  );
}
