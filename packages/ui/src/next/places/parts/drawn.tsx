// The parts that are only looked at or pressed: text, buttons, states and labels.
import { PlusIcon, RotateCwIcon, TrashIcon } from "lucide-react";

import { Badge, Count } from "../../parts/Badge";
import { Button } from "../../parts/Button";
import { Card } from "../../parts/Card";
import { State } from "../../parts/State";

/** The text's roles and its sizes. */
export function Words() {
  return (
    <Card title="Text">
      <div className="flex flex-col gap-2">
        <p className="type-hero">Good evening</p>
        <p className="type-title">A screen's title</p>
        <p className="type-section">A card's title</p>
        <p className="flex items-baseline gap-4">
          <span className="type-figure">1,284</span>
          <span className="type-value">36 min</span>
        </p>
        <p>Plain text, as most of the app is written in.</p>
        <p className="text-note text-muted-foreground">A note that explains what's above it.</p>
        <p className="font-mono">AfkBot1</p>
        <p className="flex flex-wrap items-baseline gap-x-3 gap-y-1 text-muted-foreground">
          <span className="text-tiny">Tiny</span>
          <span className="text-mark">Mark</span>
          <span className="text-xs">Small</span>
          <span className="text-note">Note</span>
          <span className="text-sm">Plain</span>
          <span className="text-base">Base</span>
          <span className="text-lg">Large</span>
          <span className="text-xl">Larger</span>
        </p>
      </div>
    </Card>
  );
}

const ROW = "flex flex-wrap items-center gap-2";

/** Every button, in its sizes and switched off. */
export function Buttons() {
  return (
    <Card title="Buttons">
      <div className="flex flex-col gap-3">
        <div className={ROW}>
          <Button>Start</Button>
          <Button variant="outline">Change</Button>
          <Button variant="ghost">Later</Button>
          <Button variant="destructive">Remove</Button>
          <Button variant="link">Show it</Button>
        </div>
        <div className={ROW}>
          <Button size="lg">Large</Button>
          <Button variant="outline">
            <PlusIcon aria-hidden />
            With a picture
          </Button>
          <Button variant="outline" size="sm">
            Small
          </Button>
          <Button variant="outline" size="icon" aria-label="Look again">
            <RotateCwIcon aria-hidden />
          </Button>
          <Button variant="ghost" size="icon-sm" aria-label="Remove AfkBot1">
            <TrashIcon aria-hidden />
          </Button>
        </div>
        <div className={ROW}>
          <Button disabled>Off</Button>
          <Button variant="outline" disabled>
            Off, outlined
          </Button>
          <Button variant="ghost" disabled>
            Off, quiet
          </Button>
          <Button variant="destructive" disabled>
            Off, removing
          </Button>
        </div>
      </div>
    </Card>
  );
}

/** How something stands, and the boxes that say so in a sentence. */
export function States() {
  return (
    <Card title="States">
      <div className="flex flex-col gap-3">
        <div className={ROW}>
          <State tone="success">Online</State>
          <State tone="info">Starting</State>
          <State tone="warning">Needs you</State>
          <State tone="destructive">Refused</State>
          <State tone="neutral">Stopped</State>
        </div>
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <State tone="success" bare>
            Online
          </State>
          <State tone="info" bare>
            Starting
          </State>
          <State tone="warning" bare>
            Needs you
          </State>
          <State tone="destructive" bare>
            Refused
          </State>
          <State tone="neutral" bare>
            Stopped
          </State>
        </div>
        <div className={ROW}>
          <Badge>Java</Badge>
          <Badge>Bedrock</Badge>
          <Count count={3} what="3 people wait for approval" />
          <Count count={120} what="120 people wait for approval" />
        </div>
        <div className="surface-alert">
          <p className="font-semibold">AfkBot1 needs you</p>
          <p className="text-muted-foreground">Microsoft wants you to sign in again.</p>
        </div>
        <div className="surface-quiet p-3">
          <p>A quiet ground, for what stands beside the rest.</p>
          <p className="text-note text-muted-foreground">And its note.</p>
        </div>
      </div>
    </Card>
  );
}
