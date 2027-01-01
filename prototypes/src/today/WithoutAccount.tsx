// A bot that has no Microsoft account, only a name, for servers that check nobody. The fleet's host has to allow it;
// what it costs is said before, not after.
import { useState } from "react";
import { TextField } from "../d10/fields";
import { Sheet } from "../shared/Sheet";
import { StepHead } from "../shared/StepHead";
import { Button } from "../shared/ui";
import { useWorld } from "../shared/world/world";

const NAME = /^\w{3,16}$/;

export function WithoutAccount({
  onBack,
  onClose,
  onAdded,
}: {
  onBack: () => void;
  onClose: () => void;
  onAdded: (bot: string) => void;
}) {
  const { world, act } = useWorld();
  const [name, setName] = useState("");
  const isTaken = world.accounts.some((one) => one.name.toLowerCase() === name.toLowerCase());
  const problem = isTaken
    ? "A bot of this fleet has that name."
    : name.length >= 3 && !NAME.test(name)
      ? "3 to 16 letters, digits or _."
      : null;
  const isReady = NAME.test(name) && !isTaken;
  const add = () => {
    if (isReady) {
      act({ type: "setup", step: { do: "offline", name } });
      onAdded(name);
    }
  };
  return (
    <Sheet
      name="without-account-sheet"
      title="Add a bot"
      onClose={onClose}
      footer={
        <>
          <Button variant="outline" onClick={onBack}>
            Back
          </Button>
          <Button data-name="add-without" className="flex-1" disabled={!isReady} onClick={add}>
            Next: its server
          </Button>
        </>
      }
    >
      <StepHead
        title="A bot without a Microsoft account"
        line="It can join only servers that let everybody in under any name."
      />
      <form
        onSubmit={(event) => {
          event.preventDefault();
          add();
        }}
      >
        <TextField
          name="offline-name"
          label="Its name in Minecraft"
          mono
          isFirst
          most={16}
          hint="You can't change it later."
          value={name}
          problem={problem}
          onChange={setName}
        />
      </form>
      <ul className="flex list-disc flex-col gap-1.5 surface-quiet p-3 pl-8">
        <li>Anybody can join such a server under this name, and take what the bot has.</li>
        <li>Nothing between the bot and its server is encrypted.</li>
      </ul>
    </Sheet>
  );
}
