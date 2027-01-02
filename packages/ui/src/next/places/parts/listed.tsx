// Lists, a table, and what stands where the content isn't.
import { BoxIcon, ServerIcon } from "lucide-react";
import { useState } from "react";

import { Badge } from "../../parts/Badge";
import { Button } from "../../parts/Button";
import { Card } from "../../parts/Card";
import { Dense } from "../../parts/Dense";
import { Row, Rows, Setting, Tile } from "../../parts/lists";
import { State } from "../../parts/State";
import { ThemeChoice } from "../../parts/ThemeChoice";
import { Empty, Failed, Loading, Shape } from "../../parts/Waits";

/** A list whose rows open something, one in a card, and the settings with the theme. */
export function Lists() {
  const [opened, setOpened] = useState<string | null>(null);
  return (
    <>
      <Rows label="Accounts">
        <Row
          picture={
            <Tile>
              <BoxIcon />
            </Tile>
          }
          name="AfkBot1"
          mark={<Badge>Java</Badge>}
          fact="Plays on Survival"
          state={
            <State tone="success" bare>
              Signed in
            </State>
          }
          onOpen={() => setOpened("AfkBot1")}
        />
        <Row
          picture={
            <Tile>
              <BoxIcon />
            </Tile>
          }
          name="AfkBot2"
          mark={<Badge>Bedrock</Badge>}
          fact="Plays nowhere yet"
          state={
            <State tone="warning" bare>
              Sign in again
            </State>
          }
          onOpen={() => setOpened("AfkBot2")}
        />
      </Rows>
      <p role="status" className="text-note text-muted-foreground">
        {opened === null
          ? "A row opens a window with the rest. Windows come next."
          : `You opened ${opened}. Windows come next.`}
      </p>
      <Card title="A list in a card">
        <Rows label="Servers" within>
          <Row
            picture={
              <Tile>
                <ServerIcon />
              </Tile>
            }
            name="Survival"
            fact="mc.example.com"
            onOpen={() => setOpened("Survival")}
          />
          <Row
            picture={
              <Tile>
                <ServerIcon />
              </Tile>
            }
            name="Skyblock"
            fact="sky.example.com"
            onOpen={() => setOpened("Skyblock")}
          />
        </Rows>
      </Card>
      <Rows label="Settings">
        <Setting name="Theme" now="How the app looks on this PC">
          <ThemeChoice />
        </Setting>
        <Setting name="Password" now="Changed 3 weeks ago">
          <Button variant="outline" size="sm">
            Change
          </Button>
        </Setting>
      </Rows>
    </>
  );
}

const LINES = [
  ["21:04", "AfkBot1", "Ate a steak"],
  ["21:02", "AfkBot1", "Sold 64 stone"],
  ["20:58", "AfkBot2", "Came online"],
] as const;

/** What's read as a table is compact in any window. */
export function Table() {
  return (
    <Card
      title="A table"
      aside={
        <Button variant="link" size="sm">
          Show older
        </Button>
      }
    >
      <Dense>
        <table className="w-full text-left">
          <thead className="text-note text-muted-foreground">
            <tr>
              <th className="py-1 pr-3 font-semibold">When</th>
              <th className="py-1 pr-3 font-semibold">Bot</th>
              <th className="py-1 font-semibold">What</th>
            </tr>
          </thead>
          <tbody>
            {LINES.map(([when, bot, what]) => (
              <tr key={when} className="border-t">
                <td className="py-1 pr-3 font-mono text-note text-muted-foreground">{when}</td>
                <td className="py-1 pr-3 font-mono">{bot}</td>
                <td className="py-1">{what}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </Dense>
    </Card>
  );
}

/** Nothing yet, on its way, and not come at all. */
export function NotThere() {
  return (
    <>
      <Card title="Nothing yet">
        <Empty title="No account yet" action={<Button>Add a bot</Button>}>
          Every bot plays with a Minecraft account of its own.
        </Empty>
      </Card>
      <Card title="On its way">
        <Loading what="your bots">
          <span className="flex items-center gap-3">
            <Shape className="size-9" />
            <span className="flex flex-col gap-2">
              <Shape className="h-3 w-28" />
              <Shape className="h-3 w-40" />
            </span>
          </span>
          <Shape className="h-3 w-full" />
          <Shape className="h-3 w-2/3" />
        </Loading>
      </Card>
      <Card title="Not come">
        <Failed onAgain={() => {}}>
          The fleet's server didn't answer. Your bots go on without this app.
        </Failed>
      </Card>
    </>
  );
}
