// What a person does outside the app, pretended: the prototype has no clipboard with an invitation, signs in
// nowhere and starts no game. Each of it is a button here, while it can be done, and really changes the made-up
// world. The strip is always there and always as high, so nothing in the app moves when something comes or goes.
import { HandIcon } from "lucide-react";
import { makeSetup } from "../shared/world/makeSetup";
import { isAwaited, pendingOf } from "../shared/world/setup";
import type { World } from "../shared/world/types";
import { cannotPlay, type GameStep, PLAYED } from "../shared/world/viewing";
import { type Action, useWorld } from "../shared/world/world";
import { BarButton } from "./BarButton";

const STEPS: readonly { what: GameStep; label: string }[] = [
  { what: "joins", label: "Your Minecraft joins" },
  { what: "walk", label: "Walk 40 blocks away" },
  { what: "walk-back", label: "Walk back to its spot" },
  { what: "fall", label: "Fall into a hole" },
  { what: "lobby", label: "Go to the lobby" },
  { what: "empty", label: "Throw its berries away" },
  { what: "die", label: "Die" },
  { what: "respawn", label: "Respawn" },
  { what: "stall", label: "Lose the connection" },
  { what: "leave", label: "Leave the game" },
];

interface Press {
  key: string;
  label: string;
  title: string;
  action: Action;
}

/** What the person could do now, outside the app. */
function pressesOf(world: World): readonly Press[] {
  const { ready, setup, view } = world;
  if (setup === null) {
    return [];
  }
  if (!ready) {
    const { step, way } = setup.door;
    const fill: Action = { type: "setup", step: makeSetup(world, "fill") };
    return step === "connect"
      ? [
          setup.role === "Owner" || way === "sign-in"
            ? {
                key: "paste",
                label: "Paste the address",
                title: "The address of the server your sign-in is on",
                action: fill,
              }
            : {
                key: "paste",
                label: "Paste the invitation",
                title: "The message sam sent you is in your clipboard",
                action: fill,
              },
        ]
      : step === "2fa"
        ? [
            {
              key: "code",
              label: "Type the code your phone shows",
              title: "As if your authenticator app showed it",
              action: fill,
            },
          ]
        : step === "codes"
          ? []
          : [
              {
                key: "fill",
                label: "Fill this page in for me",
                title: "You can type it yourself too: nothing leaves this page",
                action: fill,
              },
            ];
  }
  return [
    ...(setup.codeSince === null
      ? []
      : [
          {
            key: "microsoft",
            label: "Sign in at Microsoft",
            title: "As if you had entered the code on Microsoft's page",
            action: { type: "setup", step: { do: "signed-in" } },
          } as const,
        ]),
    ...(pendingOf(world) === null
      ? []
      : [
          {
            key: "approve",
            label: `An admin approves ${pendingOf(world)}`,
            title: "As if sam had pressed Approve",
            action: { type: "setup", step: { do: "approved" } },
          } as const,
        ]),
    ...(view === null
      ? []
      : STEPS.filter(({ what }) => cannotPlay(world, what) === null).map(
          ({ what, label }): Press => ({
            key: what,
            label,
            title: "As if you did it in your own Minecraft",
            action: { type: "view", step: { do: "game", what } },
          }),
        )),
  ];
}

/** What the person's own Minecraft has on its screen; null where it isn't about that. */
function shownIn({ view, setup, ready }: World): string | null {
  if (!ready) {
    return null;
  }
  if (view?.play != null && !view.play.isLost) {
    return view.play.isDead
      ? `Your Minecraft shows “You died!”, as ${PLAYED}.`
      : `You're in the game, as ${PLAYED}.`;
  }
  if (view?.shows != null) {
    return `Your Minecraft was sent out, and shows “${view.shows}”`;
  }
  return isAwaited(setup?.game ?? null)
    ? view?.joining == null
      ? "Your Minecraft is starting."
      : "Your Minecraft says “Joining…”"
    : null;
}

export function Outside() {
  const { world, act } = useWorld();
  const presses = pressesOf(world);
  const shows = shownIn(world);
  return (
    <section
      data-slot="outside"
      aria-label="Outside the app, pretended"
      className="flex h-9 shrink-0 items-center gap-2 overflow-x-auto border-t border-frame-accent bg-frame px-3 text-xs whitespace-nowrap text-frame-foreground"
    >
      <span className="inline-flex items-center gap-1.5 text-frame-muted">
        <HandIcon aria-hidden className="size-3.5" />
        Outside the app, pretended:
      </span>
      {shows === null ? null : <output data-slot="your-minecraft-shows">{shows}</output>}
      {presses.map(({ key, label, title, action }) => (
        <BarButton key={key} title={title} onClick={() => act(action)}>
          {label}
        </BarButton>
      ))}
      {shows === null && presses.length === 0 ? (
        <span className="text-frame-muted">nothing to do now.</span>
      ) : null}
    </section>
  );
}
