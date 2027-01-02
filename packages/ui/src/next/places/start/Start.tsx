import { Link } from "@tanstack/react-router";

import { Button } from "../../parts/Button";

/** The start while there's no screen yet: whose window this is, and the way to the parts. */
export function Start() {
  return (
    <main className="flex flex-1 flex-col items-center justify-center gap-4 p-8 text-center">
      <div className="flex flex-col gap-2">
        <h1 className="type-hero">afkfleet</h1>
        <p className="text-muted-foreground">
          This is the new interface. So far you can look at its parts.
        </p>
      </div>
      <Button asChild>
        <Link to="/parts">Show the parts</Link>
      </Button>
    </main>
  );
}
