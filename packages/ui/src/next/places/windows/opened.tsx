// The windows that the page opens: one with everything a window can hold and a second over it, a wide one
// that another takes the place of, and one with a secret.
import { useState } from "react";

import { Button } from "../../parts/Button";
import { Choice } from "../../parts/choices";
import { Field } from "../../parts/Field";
import { Help } from "../../parts/Help";
import { TextInput } from "../../parts/inputs";
import { Row, Rows } from "../../parts/lists";
import { Menu } from "../../parts/Menu";
import { Sheet } from "../../parts/Sheet";
import { State } from "../../parts/State";

interface Props {
  onClose: () => void;
}

/** An account with its settings. */
export function AccountWindow({ onClose }: Props) {
  const [over, setOver] = useState(false);
  return (
    <Sheet
      title="AfkBot1"
      mark="Java"
      onClose={onClose}
      footer={
        <>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button onClick={onClose}>Save</Button>
        </>
      }
    >
      <Field label="Name" hint="What your friends see.">
        {(props) => <TextInput {...props} defaultValue="Farm bot" />}
      </Field>
      <div className="flex items-center gap-1">
        <h3 className="type-section">Who may use it</h3>
        <Help about="Who may use it">
          <p>People on this list can start and stop the bot.</p>
        </Help>
      </div>
      <Rows label="People">
        <Row
          picture={null}
          name="A friend"
          fact="May control it"
          state={
            <State tone="success" bare>
              Online
            </State>
          }
          onOpen={() => setOver(true)}
        />
      </Rows>
      <div>
        <Menu
          trigger="Add somebody"
          items={[
            { key: "friend", label: "A friend", onChoose: () => setOver(true) },
            { key: "other", label: "Somebody else", onChoose: () => setOver(true) },
          ]}
        />
      </div>
      {over ? <FriendWindow onClose={() => setOver(false)} /> : null}
    </Sheet>
  );
}

function FriendWindow({ onClose }: Props) {
  const [may, setMay] = useState<"see" | "control">("control");
  return (
    <Sheet title="A friend" onClose={onClose}>
      <fieldset aria-label="What they may do" className="grid gap-2">
        <Choice
          title="May see it"
          about="Looks at the bot and changes nothing."
          chosen={may === "see"}
          onChoose={() => setMay("see")}
        />
        <Choice
          title="May control it"
          about="Starts and stops it, and picks its job."
          chosen={may === "control"}
          onChoose={() => setMay("control")}
        />
      </fieldset>
    </Sheet>
  );
}

/** Two windows of which one takes the other's place. */
export function WideWindow({ onClose }: Props) {
  const [isNext, setNext] = useState(false);
  return isNext ? (
    <Sheet
      key="next"
      title="What it does"
      onClose={onClose}
      wide
      footer={
        <>
          <Button variant="outline" onClick={() => setNext(false)}>
            Back
          </Button>
          <Button onClick={onClose}>Done</Button>
        </>
      }
    >
      <p>This window took the place of the one before.</p>
    </Sheet>
  ) : (
    <Sheet
      key="first"
      title="Where it plays"
      onClose={onClose}
      wide
      footer={<Button onClick={() => setNext(true)}>Next</Button>}
    >
      <p>A wide window has room for two things beside each other.</p>
    </Sheet>
  );
}

/** What shows a secret is gone at once. */
export function SecretWindow({ onClose }: Props) {
  return (
    <Sheet title="Your code" onClose={onClose} secret>
      <p>A window with a secret closes at once, and nothing of it stays on the screen.</p>
      <p className="font-mono text-xl">EXAMPLE1</p>
    </Sheet>
  );
}
