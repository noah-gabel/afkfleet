// What a person can have the bot do at once: the job's own actions, as buttons. A payout by hand gives
// everything away, so it's not here for somebody who only has Control (D3-8).
import { useState } from "react";
import { useManages } from "../../frame/rights";
import { isHere } from "../../shared/bot/state";
import { Moves } from "../../shared/motion/Moves";
import { NoPreset, PresetOff } from "../../shared/PresetOff";
import { usePreset } from "../../shared/preset";
import { Sheet } from "../../shared/Sheet";
import { Button, Panel } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { TaskProblem } from "../shared/Doing";
import { PlayerField } from "../shared/fields";
import { NowButton } from "../shared/NowButton";
import { useSetup } from "../shared/useSetup";
import { lower, TASKS } from "../shared/words";
import { type ActionId, jobInfo } from "./declared";

const LABELS: Record<ActionId, string> = {
  sell: "Sell now",
  auction: "List now",
  payout: "Pay out now",
  balance: "Check balance",
};

export function QuickActions({ bot }: { bot: Bot }) {
  const { act } = useWorld();
  const [setup, change] = useSetup(bot, "a");
  const preset = usePreset()(bot);
  const manages = useManages()(bot);
  const [asking, setAsking] = useState(false);
  if (preset !== "on") {
    return (
      <Panel name="quick-actions" title="Quick actions">
        {preset === "none" ? (
          <NoPreset bot={bot} what="They" />
        ) : (
          <PresetOff why="to sell and pay out" />
        )}
      </Panel>
    );
  }
  if (!isHere(bot)) {
    return (
      <Panel name="quick-actions" title="Quick actions">
        <p className="text-muted-foreground">Sell, pay out and check while the bot is online.</p>
      </Panel>
    );
  }
  const { turns } = bot;
  const actions = jobInfo(setup.job).actions.filter((one) => manages || one !== "payout");
  const waits = turns?.waiting.find((one) => one.clicked);
  const waiting = turns?.plan.tasks.find((task) => task.key === waits?.key);
  return (
    <Panel name="quick-actions" title="Quick actions">
      <Moves className="flex flex-wrap gap-2">
        {actions.map((id) =>
          // Without a receiver there's nobody to send it to: that's asked first.
          id === "payout" && setup.payout.to === "" ? (
            <Button
              key={id}
              data-name="quick-action"
              data-key={id}
              variant="outline"
              size="sm"
              aria-label={`${LABELS[id]}, ${bot.name}`}
              onClick={() => setAsking(true)}
            >
              {LABELS[id]}
            </Button>
          ) : (
            <NowButton
              key={id}
              bot={bot}
              task={id}
              label={LABELS[id]}
              name={`${LABELS[id]}, ${bot.name}`}
            />
          ),
        )}
      </Moves>
      {waiting === undefined || turns?.turn == null ? null : (
        <p className="mt-2 text-note text-muted-foreground">
          {TASKS[waiting.kind].now}: waiting, the bot is {lower(TASKS[turns.turn.kind].doing)}.
        </p>
      )}
      {/* A payout's problem has no switch to stand on while the background task is off. */}
      {setup.payout.on ? null : (
        <div className="mt-2 empty:hidden">
          <TaskProblem bot={bot} task="payout" />
        </div>
      )}
      {asking ? (
        <PayoutSheet
          onClose={() => setAsking(false)}
          onPay={(to) => {
            setAsking(false);
            change({ ...setup, payout: { ...setup.payout, to } });
            act({ type: "now", bot: bot.name, task: "payout" });
          }}
        />
      ) : null}
    </Panel>
  );
}

function PayoutSheet({ onClose, onPay }: { onClose: () => void; onPay: (to: string) => void }) {
  const [to, setTo] = useState("");
  return (
    <Sheet
      name="payout-window"
      title="Pay out now"
      onClose={onClose}
      footer={
        <Button className="flex-1" disabled={to === ""} onClick={() => onPay(to)}>
          {to === "" ? "Say who gets it first" : `Send everything to ${to}`}
        </Button>
      }
    >
      <p className="text-muted-foreground">It sends everything it has to one player.</p>
      <PlayerField label="To" value={to} onChange={setTo} />
    </Sheet>
  );
}
