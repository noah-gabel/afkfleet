// What opens, closes and moves, with made-up names (docs/design/build-plan.md, number 3): open each, close
// it, and turn it around in the middle. Number 21 of that plan takes the page out.
import { Link } from "@tanstack/react-router";
import { EllipsisIcon } from "lucide-react";
import { useState } from "react";

import { useWindows } from "../../frame/windows";
import { Button } from "../../parts/Button";
import { Card } from "../../parts/Card";
import { Confirm } from "../../parts/Confirm";
import { Switch } from "../../parts/choices";
import { Help } from "../../parts/Help";
import { Rows, Setting } from "../../parts/lists";
import { Menu } from "../../parts/Menu";
import { Title } from "../../parts/Title";
import { AccountWindow, SecretWindow, WideWindow } from "./opened";

type Opened = "account" | "wide" | "secret";

/** The page. */
export function WindowsPage() {
  const [opened, setOpened] = useState<Opened | null>(null);
  const close = () => setOpened(null);
  return (
    <main className="mx-auto flex w-full max-w-list flex-col gap-cards p-4">
      <Title title="Windows and motion">
        <Button variant="outline" asChild>
          <Link to="/parts">Back</Link>
        </Button>
      </Title>
      <Card title="Windows">
        <div className="flex flex-wrap gap-2">
          <Button onClick={() => setOpened("account")}>Open a window</Button>
          <Button variant="outline" onClick={() => setOpened("wide")}>
            Open a wide one
          </Button>
          <Button variant="outline" onClick={() => setOpened("secret")}>
            Open one with a secret
          </Button>
        </div>
      </Card>
      <Menus />
      <Questions />
      <Rows label="Settings">
        <BlurSetting />
      </Rows>
      {opened === "account" ? <AccountWindow onClose={close} /> : null}
      {opened === "wide" ? <WideWindow onClose={close} /> : null}
      {opened === "secret" ? <SecretWindow onClose={close} /> : null}
    </main>
  );
}

const SERVERS = ["Survival", "Skyblock", "Creative"];

/** A menu to pick from, one behind a picture at the right edge, and a "?". */
function Menus() {
  const [server, setServer] = useState("Survival");
  return (
    <Card
      title="Menus"
      aside={
        <span className="flex items-center gap-1">
          <Help about="Menus">
            <p>A menu is for a few things that fit in a word or two.</p>
            <p className="text-muted-foreground">Anything longer gets a window.</p>
          </Help>
          <Menu
            label="More"
            trigger={<EllipsisIcon aria-hidden />}
            variant="ghost"
            size="icon-sm"
            align="right"
            items={[
              { key: "first", label: "Back to Survival", onChoose: () => setServer("Survival") },
            ]}
          />
        </span>
      }
    >
      <Menu
        trigger={`Server: ${server}`}
        items={SERVERS.map((name) => ({
          key: name,
          label: name,
          isCurrent: name === server,
          onChoose: () => setServer(name),
        }))}
      />
    </Card>
  );
}

/** What only needs a yes is asked in its place. */
function Questions() {
  const [asks, setAsks] = useState<"stop" | "remove" | null>(null);
  const done = () => setAsks(null);
  return (
    <Card title="Questions">
      <div className="flex flex-col gap-3">
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" onClick={() => setAsks("stop")}>
            Stop AfkBot1
          </Button>
          <Button variant="destructive" onClick={() => setAsks("remove")}>
            Remove AfkBot1
          </Button>
        </div>
        {asks === "stop" ? (
          <Confirm key="stop" yes="Stop it" onYes={done} onNo={done}>
            AfkBot1 leaves Survival and stays offline until somebody starts it.
          </Confirm>
        ) : null}
        {asks === "remove" ? (
          <Confirm key="remove" yes="Remove it" isRemoving onYes={done} onNo={done}>
            AfkBot1 and its job are gone for good. Its Minecraft account stays.
          </Confirm>
        ) : null}
      </div>
    </Card>
  );
}

function BlurSetting() {
  const { isBlurred, setBlurred } = useWindows();
  return (
    <Setting name="Blur" now="Blurs the page behind a window. Turn it off if the app feels slow.">
      <Switch label="Blur" on={isBlurred} onChange={setBlurred} />
    </Setting>
  );
}
