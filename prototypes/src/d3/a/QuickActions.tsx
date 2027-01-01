// What a person can have the bot do at once: the job's own actions, as buttons. A payout by hand gives
// everything away, so it's not here for somebody who only has Control (D3-8). Without a receiver that's
// asked under the buttons, where the press was: a sheet is for setting up, not for confirming (D2-7).
import { CoinsIcon, GavelIcon, type LucideIcon, SendIcon, WalletIcon } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { MadeButtons } from "../../d10/MadeButtons";
import { useManages } from "../../frame/rights";
import { useActivity } from "../../shared/activity";
import { isHere, ONLY_ONLINE } from "../../shared/bot/state";
import { LockedNote } from "../../shared/locked";
import { Moves } from "../../shared/motion/Moves";
import { useComing } from "../../shared/motion/useComing";
import { NoPreset } from "../../shared/NoPreset";
import { useBrings, usePreset } from "../../shared/preset";
import { Button, Panel } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { TaskProblem } from "../shared/Doing";
import { PlayerField } from "../shared/fields";
import { NowButton } from "../shared/NowButton";
import { setupOf, useSetup } from "../shared/useSetup";
import { lower, TASKS } from "../shared/words";
import { type ActionId, jobInfo } from "./declared";

const ICONS: Record<ActionId, LucideIcon> = {
  sell: CoinsIcon,
  auction: GavelIcon,
  payout: SendIcon,
  balance: WalletIcon,
};
const LABELS: Record<ActionId, string> = {
  sell: "Sell now",
  auction: "List now",
  payout: "Pay out now",
  balance: "Check balance",
};

export function QuickActions({ bot }: { bot: Bot }) {
  return (
    <Panel name="quick-actions" title="Quick actions" aside={<LockedNote bot={bot} />}>
      <QuickButtons bot={bot} />
    </Panel>
  );
}

/** The same without a card around it, for D4's strip over the stage. */
export function QuickButtons({ bot }: { bot: Bot }) {
  const { made } = jobInfo(setupOf(bot).job);
  return made === undefined ? (
    <OurButtons bot={bot} />
  ) : isHere(bot) ? (
    <MadeButtons bot={bot} made={made} />
  ) : (
    <p className="text-muted-foreground">{ONLY_ONLINE}</p>
  );
}

function OurButtons({ bot }: { bot: Bot }) {
  const { act } = useWorld();
  const [setup, change] = useSetup(bot);
  const preset = usePreset()(bot);
  const brings = useBrings()(bot);
  const manages = useManages()(bot);
  const { presets } = useActivity();
  const [asking, setAsking] = useState(false);
  const buttons = useRef<HTMLDivElement>(null);
  if (preset !== "on") {
    return <NoPreset bot={bot} what="They" />;
  }
  if (!isHere(bot)) {
    return <p className="text-muted-foreground">{ONLY_ONLINE}</p>;
  }
  const { turns } = bot;
  /** The keyboard goes on from the button that asked, which is another one once there's a receiver. */
  const focusPayout = () =>
    requestAnimationFrame(() =>
      buttons.current
        ?.querySelector<HTMLElement>('button[data-key="payout"], [data-key="payout"] button')
        ?.focus({ preventScroll: true }),
    );
  const actions = jobInfo(setup.job).actions.filter(
    (one) => brings(one) && (manages || one !== "payout"),
  );
  const waits = turns?.waiting.find((one) => one.clicked);
  const waiting = turns?.plan.tasks.find((task) => task.key === waits?.key);
  return (
    <>
      <div ref={buttons}>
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
                aria-expanded={asking}
                onClick={() => setAsking(!asking)}
              >
                <SendIcon aria-hidden />
                {LABELS[id]}
              </Button>
            ) : (
              <NowButton
                key={id}
                bot={bot}
                task={id}
                label={LABELS[id]}
                icon={ICONS[id]}
                name={`${LABELS[id]}, ${bot.name}`}
              />
            ),
          )}
        </Moves>
      </div>
      {waiting === undefined || turns?.turn == null ? null : (
        <p className="mt-2 text-note text-muted-foreground">
          {TASKS[waiting.kind].now}: waiting, the bot is {lower(TASKS[turns.turn.kind].doing)}.
        </p>
      )}
      {/* A payout's problem has no switch to stand on while the background task is off. */}
      {setup.payout.on ? null : (
        <div className="mt-2 empty:hidden">
          <TaskProblem bot={bot} task="payout" />
          <presets.Unsure bot={bot} />
        </div>
      )}
      {asking ? (
        <PayoutTo
          onCancel={() => {
            setAsking(false);
            focusPayout();
          }}
          onPay={(to) => {
            setAsking(false);
            change({ ...setup, payout: { ...setup.payout, to } });
            act({ type: "now", bot: bot.name, task: "payout" });
            focusPayout();
          }}
        />
      ) : null}
    </>
  );
}

/** Who gets it, and the press that sends it. */
function PayoutTo({ onCancel, onPay }: { onCancel: () => void; onPay: (to: string) => void }) {
  const [to, setTo] = useState("");
  const coming = useComing<HTMLFieldSetElement>();
  const field = useRef<HTMLDivElement>(null);
  useEffect(() => field.current?.querySelector("input")?.focus({ preventScroll: true }), []);
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      event.preventDefault();
      onCancel();
    }
  };
  return (
    <fieldset
      ref={coming}
      data-name="payout-to"
      aria-label="Pay out now"
      onKeyDown={onKeyDown}
      className="mt-2.5 flex min-w-0 flex-col gap-2.5 rule-t pt-2.5"
    >
      <div ref={field}>
        <PlayerField
          label="Who gets the money?"
          hint="It sends everything it has."
          live
          value={to}
          onChange={setTo}
        />
      </div>
      <div className="flex flex-wrap gap-2">
        <Button size="sm" disabled={to === ""} onClick={() => onPay(to)}>
          {to === "" ? "Say who gets it first" : `Send everything to ${to}`}
        </Button>
        <Button size="sm" variant="ghost" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </fieldset>
  );
}
