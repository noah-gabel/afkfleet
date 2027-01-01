// A list of steps as the script that does the same: for who wants to go on in the script, and for a try.
import type { Made, Message, Step, StepKind } from "./types";

const LINES: Readonly<Record<StepKind, (step: Step, key: string) => string>> = {
  look: ({ yaw, pitch }) => `look.at(${yaw}, ${pitch});`,
  "look-around": ({ yaw, pitch }) =>
    `look.turn(random.between(-${yaw}, ${yaw}), random.between(-${pitch}, ${pitch}));`,
  jump: () => "keys.jump.tap();",
  sneak: ({ on }) => `keys.sneak.${on ? "hold" : "release"}();`,
  swing: () => "mouse.left.tap();",
  use: () => "mouse.right.tap();",
  hold: ({ on }) => `mouse.right.${on ? "hold" : "release"}();`,
  attack: () => "mouse.left.tap();",
  slot: ({ slot }) => `hotbar.select(${slot});`,
  say: (_, key) => `chat.send("${key}");`,
};

/** `made` with its steps as a script that does the same. */
export function asScript(made: Made): Made {
  const messages: Message[] = [];
  const line = (one: Step): string => {
    const key = `say_${one.id}`;
    if (one.does === "say") {
      messages.push({ key, text: one.text, values: [] });
    }
    return LINES[one.does](one, key);
  };
  const { join, online, respawn } = made.steps;
  const name = (one: Step) => `${one.does.replaceAll("-", "_")}_${one.id}`;
  const due = ({ every, more }: Step) =>
    more === 0 ? `${every * 1_000}` : `random.between(${every * 1_000}, ${(every + more) * 1_000})`;
  const timer = (one: Step) => `    timer.after(${due(one)}, "${name(one)}");`;
  const cases = online.map(
    (one) =>
      `        "${name(one)}" => {\n            ${
        one.chance === 100
          ? line(one)
          : `if random.chance(${one.chance}) {\n                ${line(one)}\n            }`
      }\n        ${timer(one)}\n        }`,
  );
  const parts = [
    `// What it does when it's in the game.\nfn on_join(first) {\n${[...join.map((one) => `    ${line(one)}`), ...online.map(timer)].join("\n")}\n}`,
    ...(online.length === 0
      ? []
      : [
          `// Each step comes round by itself.\nfn on_timer(name) {\n    switch name {\n${cases.join("\n")}\n    }\n}`,
        ]),
    ...(respawn.length === 0
      ? []
      : [`fn on_respawn() {\n${respawn.map((one) => `    ${line(one)}`).join("\n")}\n}`]),
  ];
  return { ...made, does: "script", script: `${parts.join("\n\n")}\n`, messages };
}
