// A button whose check takes a moment, then says what it found.
import { useEffect, useState } from "react";
import { Button } from "../shared/ui";

export function CheckButton({ name, found }: { name: string; found: string }) {
  const [phase, setPhase] = useState<"idle" | "busy" | "done">("idle");
  useEffect(() => {
    if (phase === "idle") {
      return;
    }
    const timer = window.setTimeout(
      () => setPhase(phase === "busy" ? "done" : "idle"),
      phase === "busy" ? 1200 : 3000,
    );
    return () => window.clearTimeout(timer);
  }, [phase]);
  return (
    <Button
      variant="outline"
      size="sm"
      aria-disabled={phase !== "idle"}
      onClick={() => {
        if (phase === "idle") {
          setPhase("busy");
        }
      }}
    >
      <output>{phase === "idle" ? name : phase === "busy" ? "Checking…" : found}</output>
    </Button>
  );
}
